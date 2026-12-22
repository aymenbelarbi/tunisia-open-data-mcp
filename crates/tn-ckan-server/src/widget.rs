//! The table preview an assistant that supports MCP Apps shows for `read_tabular_resource`
//! (#445, ADR-0014).
//!
//! The server serves one page as an MCP resource and names it on one tool. A host that
//! knows MCP Apps fetches the page, puts it in a sandboxed frame and hands it the tool's
//! result; every other client ignores the extra metadata and gets the answer it always got.
//!
//! What this module may never become is a way to read anything: the one resource is a
//! page compiled into the program, the same for every caller. It holds no portal content,
//! takes no parameter, and any other address is refused.

use std::sync::OnceLock;

use rmcp::model::{
    CacheScope, ListResourcesResult, MetaObject, ReadResourceResult, Resource, ResourceContents,
    Tool,
};
use serde_json::json;

/// The address of the page. `ui://` is the scheme MCP Apps hosts look for.
pub const TABLE_PREVIEW_URI: &str = "ui://tn-gov-data/table-preview.html";

/// The type that tells a host to draw the page, not show its source.
pub const MCP_APP_MIME_TYPE: &str = "text/html;profile=mcp-app";

/// The one tool whose result the page draws.
pub const PREVIEWED_TOOL: &str = "read_tabular_resource";

/// What the tool's description says about the page, so a model knows the user sees the rows.
pub const PREVIEW_SENTENCE: &str =
    "In an assistant that supports MCP Apps, the user is also shown these rows as a table.";

/// The page, with a marker where the SDK goes.
const TEMPLATE: &str = include_str!("../widget/table.html");

/// The MCP Apps SDK, copied unchanged from npm (`widget/THIRD-PARTY-NOTICES.txt`).
const SDK: &str = include_str!("../widget/ext-apps-app-with-deps.js");

/// Where the SDK is inlined. A host's frame loads no script from another origin, so the
/// page has to carry it.
const MARKER: &str = "/*__EXT_APPS_BUNDLE__*/";

/// The SDK file ends with a module export list. A page script is not imported by anything,
/// so the list becomes one global object the page reads its names from.
const GLOBAL: &str = "globalThis.ExtApps=";

/// How long a client may keep the page and the list: they cannot change while this program
/// runs, like the tool list.
const PAGE_TTL_MS: u64 = tn_mcp_common::SURFACE_TTL_MS;

/// The page as served: the template with the SDK inlined. Built once.
#[must_use]
pub(crate) fn page() -> &'static str {
    static PAGE: OnceLock<String> = OnceLock::new();
    PAGE.get_or_init(|| TEMPLATE.replacen(MARKER, &sdk_as_global(SDK), 1))
}

/// `…;export{a as B,c};` becomes `…;globalThis.ExtApps={B:a,c:c};`.
///
/// A file without a trailing export list is returned unchanged; the tests below fail on the
/// file kept here if that ever happens, so it cannot reach a release unnoticed.
fn sdk_as_global(sdk: &str) -> String {
    let trimmed = sdk.trim_end();
    let Some(start) = trimmed.rfind("export{") else {
        return sdk.to_owned();
    };
    let Some(list) = trimmed
        .get(start + "export{".len()..)
        .and_then(|rest| rest.strip_suffix(';').or(Some(rest)))
        .and_then(|rest| rest.strip_suffix('}'))
    else {
        return sdk.to_owned();
    };
    if list.contains(['{', '}', ';']) {
        return sdk.to_owned();
    }
    let members: Vec<String> = list
        .split(',')
        .map(|member| {
            let member = member.trim();
            match member.split_once(" as ") {
                Some((local, exported)) => format!("{}:{}", exported.trim(), local.trim()),
                None => format!("{member}:{member}"),
            }
        })
        .collect();
    let body = trimmed.get(..start).unwrap_or_default();
    format!("{body}{GLOBAL}{{{}}};\n", members.join(","))
}

/// The resource as `resources/list` names it.
#[must_use]
pub(crate) fn resource() -> Resource {
    Resource::new(TABLE_PREVIEW_URI, "table-preview")
        .with_title("Table preview")
        .with_description(
            "A page that draws the rows of a read_tabular_resource result as a table. It is the same for every caller, holds no portal data and loads nothing from the network.",
        )
        .with_mime_type(MCP_APP_MIME_TYPE)
        .with_size(page().len() as u64)
}

/// The answer to `resources/list`: the one page, complete, cacheable by anyone.
#[must_use]
pub(crate) fn resource_list() -> ListResourcesResult {
    ListResourcesResult::with_all_items(vec![resource()])
        .with_ttl_ms(PAGE_TTL_MS)
        .with_cache_scope(CacheScope::Public)
}

/// The answer to `resources/read` for `uri`, or `None` for any address but the page's.
#[must_use]
pub(crate) fn read(uri: &str) -> Option<ReadResourceResult> {
    (uri == TABLE_PREVIEW_URI).then(|| {
        ReadResourceResult::new(vec![
            ResourceContents::text(page(), TABLE_PREVIEW_URI).with_mime_type(MCP_APP_MIME_TYPE),
        ])
        .with_ttl_ms(PAGE_TTL_MS)
        .with_cache_scope(CacheScope::Public)
    })
}

/// The longest address a not-found error sends back. The page's own address is 35 bytes;
/// anything far longer is the caller's text, and repeating it would only double the answer.
const ECHOED_URI_LIMIT: usize = 2_048;

/// The error for any address but the page's.
///
/// It names the address that was asked for in `data.uri`, as the protocol's 2026-07-28
/// revision recommends (SEP-2164), so a client reading several resources can tell which
/// read failed. The address is the caller's own and goes back to the caller alone; it is
/// left out when it is longer than [`ECHOED_URI_LIMIT`].
#[must_use]
pub(crate) fn not_found(uri: &str) -> rmcp::ErrorData {
    let data = (uri.len() <= ECHOED_URI_LIMIT).then(|| json!({ "uri": uri }));
    rmcp::ErrorData::resource_not_found(
        "this server has one resource, the table preview page",
        data,
    )
}

/// Name the page on the tool it previews, and say so in its description.
///
/// Both spellings of the key are written: `ui.resourceUri` is the current one, and
/// `ui/resourceUri` is the one earlier hosts read (the SDK's own server helper writes both).
/// Every other tool is returned as it came.
#[must_use]
pub(crate) fn with_preview(mut tool: Tool) -> Tool {
    if tool.name != PREVIEWED_TOOL {
        return tool;
    }
    let mut meta = tool.meta.take().map(|meta| meta.0).unwrap_or_default();
    meta.insert("ui".to_owned(), json!({ "resourceUri": TABLE_PREVIEW_URI }));
    meta.insert("ui/resourceUri".to_owned(), json!(TABLE_PREVIEW_URI));
    tool.meta = Some(MetaObject(meta));
    let base = tool.description.take().unwrap_or_default();
    tool.description = Some(format!("{base} {PREVIEW_SENTENCE}").into());
    tool
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

    use sha2::{Digest, Sha256};

    use super::*;

    /// The SDK file's SHA-256, as `widget/THIRD-PARTY-NOTICES.txt` records it.
    const SDK_SHA256: &str = "be6f5bafeff83ef89d8722df37714f462e87704cd9ed9ea01e9cb289ae40b3f2";

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// A changed SDK file is a changed third-party program inside every server: it is
    /// replaced on purpose, with the notices file and this constant, or not at all.
    #[test]
    fn the_sdk_file_is_the_one_the_notices_record() {
        assert_eq!(hex(&Sha256::digest(SDK.as_bytes())), SDK_SHA256);
        let notices = include_str!("../widget/THIRD-PARTY-NOTICES.txt");
        assert!(
            notices.contains(SDK_SHA256),
            "widget/THIRD-PARTY-NOTICES.txt must record the checksum of the file kept beside it"
        );
    }

    /// The browser check is run by hand, so what it passed is recorded by checksum in the
    /// reference page. Editing the page without running the check again fails here.
    #[test]
    fn the_page_is_the_one_the_browser_check_passed() {
        let recorded = format!("sha256:{}", hex(&Sha256::digest(TEMPLATE.as_bytes())));
        let reference = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/04-ops-reference/TABLE-PREVIEW.md"
        ))
        .expect("docs/04-ops-reference/TABLE-PREVIEW.md");
        assert!(
            reference.contains(&recorded),
            "widget/table.html changed: run scripts/widget-check/check.sh, then write \
             `{recorded}` and the date in docs/04-ops-reference/TABLE-PREVIEW.md"
        );
    }

    /// Every client that reads the page pays for its size, so the reference page states it.
    /// A changed page or SDK file changes the size, and the stated figure with it.
    #[test]
    fn the_page_is_the_size_the_reference_page_states() {
        let bytes = page().len();
        let digits = bytes.to_string();
        let split = digits.len().saturating_sub(3);
        let stated = format!("{},{} bytes", &digits[..split], &digits[split..]);
        let reference = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/04-ops-reference/TABLE-PREVIEW.md"
        ))
        .expect("docs/04-ops-reference/TABLE-PREVIEW.md");
        assert!(
            reference.contains(&stated),
            "the page is {stated}; docs/04-ops-reference/TABLE-PREVIEW.md must say so"
        );
        assert!(bytes < 300_000, "the page is {bytes} bytes");
    }

    #[test]
    fn the_marker_appears_once_and_is_replaced_by_the_sdk() {
        assert_eq!(TEMPLATE.matches(MARKER).count(), 1);
        let page = page();
        assert!(!page.contains(MARKER));
        assert!(page.len() > TEMPLATE.len() + SDK.len() - 4096);
    }

    /// The page reads `App` and three style helpers from the global; if the SDK's export
    /// list were not found, the page would load and draw nothing.
    #[test]
    fn the_sdk_export_list_becomes_the_global_the_page_reads() {
        let page = page();
        let global = page
            .rfind(GLOBAL)
            .expect("the export list was not rewritten");
        let object = &page[global..];
        let object = &object[..object.find("};").unwrap()];
        for name in [
            "App",
            "applyDocumentTheme",
            "applyHostStyleVariables",
            "applyHostFonts",
        ] {
            assert!(
                object.contains(&format!("{name}:")) || object.contains(&format!(",{name}:")),
                "the SDK no longer exports {name}"
            );
        }
        assert!(!sdk_as_global(SDK).contains("export{"));
    }

    #[test]
    fn an_export_list_is_rewritten_member_by_member() {
        assert_eq!(
            sdk_as_global("var a=1,c=2;export{a as B,c};\n"),
            "var a=1,c=2;globalThis.ExtApps={B:a,c:c};\n"
        );
        assert_eq!(sdk_as_global("var a=1;"), "var a=1;");
    }

    /// A host's frame allows nothing from another origin, and this project sends a user's
    /// browser nowhere: the page we wrote names no address at all, and holds no markup that
    /// could load one.
    #[test]
    fn the_page_we_wrote_names_no_other_origin() {
        let lower = TEMPLATE.to_lowercase();
        for needle in [
            "http://",
            "https://",
            "//cdn",
            "<link",
            "<img",
            "<iframe",
            "src=",
            "@import",
            "url(",
            "fetch(",
            "xmlhttprequest",
            "websocket",
            "sendbeacon",
            "innerhtml",
            "outerhtml",
            "insertadjacenthtml",
            "document.write",
            "eval(",
        ] {
            assert_eq!(
                lower.matches(needle).count(),
                0,
                "widget/table.html holds `{needle}`"
            );
        }
    }

    #[test]
    fn only_the_page_address_is_read() {
        let result = read(TABLE_PREVIEW_URI).expect("the page is served");
        let value = serde_json::to_value(&result).unwrap();
        assert_eq!(value["contents"][0]["uri"], TABLE_PREVIEW_URI);
        assert_eq!(value["contents"][0]["mimeType"], MCP_APP_MIME_TYPE);
        assert_eq!(
            value["contents"][0]["text"].as_str().unwrap().len(),
            page().len()
        );
        for other in [
            "",
            "ui://tn-gov-data/",
            "ui://tn-gov-data/table-preview.html?x=1",
            "ui://tn-gov-data/other.html",
            "file:///etc/passwd",
            "https://catalog.data.gov.tn/",
        ] {
            assert!(read(other).is_none(), "{other} was served");
        }
    }

    #[test]
    fn the_not_found_error_names_the_address_asked_for() {
        // SEP-2164: `data.uri` lets a client tell which of several reads failed (#513).
        let error = not_found("ui://tn-gov-data/other.html");
        assert_eq!(error.code, rmcp::model::ErrorCode::RESOURCE_NOT_FOUND);
        assert_eq!(
            error.data,
            Some(json!({ "uri": "ui://tn-gov-data/other.html" }))
        );
        // The message says what the server has and repeats nothing the caller sent.
        assert!(!error.message.contains("other.html"));
    }

    #[test]
    fn an_overlong_address_is_not_sent_back() {
        let at_the_limit = "u".repeat(ECHOED_URI_LIMIT);
        assert_eq!(
            not_found(&at_the_limit).data,
            Some(json!({ "uri": at_the_limit }))
        );
        let past_it = "u".repeat(ECHOED_URI_LIMIT + 1);
        assert_eq!(not_found(&past_it).data, None);
    }

    #[test]
    fn the_list_holds_the_one_page() {
        let value = serde_json::to_value(resource_list()).unwrap();
        let resources = value["resources"].as_array().unwrap();
        assert_eq!(resources.len(), 1);
        assert_eq!(resources[0]["uri"], TABLE_PREVIEW_URI);
        assert_eq!(resources[0]["mimeType"], MCP_APP_MIME_TYPE);
        assert_eq!(resources[0]["size"], page().len());
        assert!(value.get("nextCursor").is_none());
    }
}

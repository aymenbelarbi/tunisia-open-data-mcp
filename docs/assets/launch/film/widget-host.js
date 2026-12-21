/* What stands in for an assistant when the film draws the project's table preview page.
   render.cjs puts this where the page expects the MCP Apps bridge. It hands the page the reply
   captured from the 1.0.0 build and the film's colours as host style variables, which is what
   a real host does. The page itself is the repository's file, unchanged. */
globalThis.ExtApps = (() => {
  const film = window.parent.__filmHost;
  const face = document.createElement("style");
  face.textContent =
    '@font-face{font-family:"Geist";src:url("/fonts/geist-latin-wght-normal.woff2") format("woff2");font-weight:100 900}' +
    '@font-face{font-family:"Geist Mono";src:url("/fonts/geist-mono-latin-wght-normal.woff2") format("woff2");font-weight:100 900}';
  document.head.append(face);
  class App {
    async connect() {
      queueMicrotask(() => {
        if (this.ontoolinput) this.ontoolinput({ arguments: film.arguments });
        if (this.ontoolresult) this.ontoolresult(film.result);
        window.__shown = true;
      });
    }
    getHostContext() { return { theme: "dark", styles: { variables: film.variables } }; }
  }
  return {
    App,
    applyDocumentTheme: (theme) => { document.documentElement.style.colorScheme = theme; },
    applyHostStyleVariables: (vars) => { for (const [k, v] of Object.entries(vars)) document.documentElement.style.setProperty(k, v); },
    applyHostFonts: () => {},
  };
})();

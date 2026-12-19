// The host side of the check: the SDK's own AppBridge talking to the widget in a sandboxed frame.
import { AppBridge, PostMessageTransport } from "@modelcontextprotocol/ext-apps/app-bridge";

window.hostLog = { opened: [], sizes: [], initialized: false, messages: [] };
window.startHost = async (hostContext) => {
  const frame = document.getElementById("frame");
  const bridge = new AppBridge(null, { name: "widget-check", version: "0" }, { openLinks: {} }, { hostContext });
  bridge.oninitialized = () => { window.hostLog.initialized = true; };
  bridge.onopenlink = async (params) => { window.hostLog.opened.push(params.url); return {}; };
  bridge.onsizechange = (params) => { window.hostLog.sizes.push(params); if (params.height) frame.style.height = `${params.height}px`; };
  await bridge.connect(new PostMessageTransport(frame.contentWindow, frame.contentWindow));
  window.bridge = bridge;
  // Listen first, load second: the widget speaks as soon as it loads.
  frame.src = "/widget.html";
};

"""The same server as a Modal web function, the older way, kept for comparison.

deploy.sh is the better way for this server: it runs the image as it is, and this file needs
Python beside the program. Modal answers a request that takes longer than 150 seconds with a
redirect, which MCP clients do not follow.

    PROGRAM=./tn-opendata-mcp PUBLIC_HOST=workspace--tn-mcp.modal.run modal deploy web_function.py

PROGRAM is the static x86-64 program. The address is known before the first deployment: the name of
your workspace, two hyphens, and the label below. The secret tn-mcp-token holds TN_MCP_TOKEN, and
deploy.sh shows how to make it.
"""

import os
import subprocess

import modal

PORT = 8080

app = modal.App("tn-mcp-web")
image = (
    modal.Image.debian_slim(python_version="3.13")
    .apt_install("ca-certificates")
    .add_local_file(os.environ.get("PROGRAM", "tn-opendata-mcp"), "/usr/local/bin/tn-opendata-mcp", copy=True)
    .run_commands("chmod 0755 /usr/local/bin/tn-opendata-mcp")
    .env(
        {
            "TN_MCP_TRANSPORT": "http",
            "TN_MCP_BIND": f"0.0.0.0:{PORT}",
            "TN_MCP_ALLOWED_HOSTS": os.environ.get("PUBLIC_HOST", "not-yet-known.invalid"),
            "TN_MCP_LEGACY_SESSIONS": "0",
            "TN_LOG_FORMAT": "json",
            "RUST_LOG": "info",
        }
    )
)


@app.cls(
    image=image,
    secrets=[modal.Secret.from_name("tn-mcp-token", required_keys=["TN_MCP_TOKEN"])],
    cpu=(0.125, 2.0),
    memory=(512, 2048),
    max_containers=1,
    timeout=600,
)
# Without this line each container takes one request at a time.
@modal.concurrent(max_inputs=32)
class Server:
    @modal.enter()
    def start(self):
        # Modal runs containers as root. The program does not need it.
        self.process = subprocess.Popen(["/usr/local/bin/tn-opendata-mcp"], user=65532, group=65532)

    @modal.web_server(PORT, startup_timeout=30, label="tn-mcp")
    def serve(self):
        pass

    @modal.exit()
    def stop(self):
        self.process.terminate()
        self.process.wait(timeout=25)

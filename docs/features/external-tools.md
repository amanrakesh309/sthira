# Tools Sthira can use (development)

Settings → Agent connections separates **Tools Sthira can use** from **Apps using Sthira**. The latter gives an external client scoped access to Sthira; the former lets the native workspace agent propose calls to an explicitly configured local MCP server.

## Connect and use a tool

1. Install a trusted local MCP stdio server. Enter an absolute executable path and a JSON array of arguments in Settings. No shell command is evaluated. Keep secrets out of arguments and connection names.
2. Select **Discover tools**. This explicitly launches the server and negotiates MCP initialization/tool discovery. Local servers have your operating-system user's access; Sthira does not sandbox their filesystem or network activity.
3. Select up to sixteen tools and save the connection. No tool is preselected.
4. On a new Agent request, allow up to four saved connections. The default is none; follow-ups inherit the original connection revisions without widening access. Document chat cannot use these tools.
5. The agent proposes a tool name, arguments and reason, then the engine pauses generation for review. Review the configured server and exact arguments, then choose **Run tool once** or dismiss. Every call requires this review, including tools labelled read-only by their server.
6. Inspect the actual tool output in Agent activity. Send a follow-up to let the agent use it as untrusted context. A server's output is not verified workspace evidence and cannot grant tools or change scope.

Sthira rechecks the connection grant, selected tool schema, source versions and scope before dispatch. Approval is consumed in SQLite before the external call. Timeout, cancellation, server failure or interruption can leave uncertain external effects; Sthira records that uncertainty and never automatically retries the call. Revoking a connection blocks pending calls and prevents using a result returned after revocation. It cannot undo external effects already performed.

## Bounds and current scope

The client supports negotiated MCP stdio versions 2024-11-05, 2025-03-26, 2025-06-18 and 2025-11-25. Discovery has a 20-second budget, calls a 45-second budget, protocol messages a 64 KiB cap, tool results a 24 KiB cap and arguments a 12 KiB cap. Discovery is bounded to 64 tools across four pages. Server-initiated client requests are refused. Sthira does not forward its provider credentials or access tokens in the server's environment.

This first development version supports local stdio servers. Remote Streamable HTTP, OAuth, per-connection secret injection and unattended tools are not implemented. Configuring a server does not imply parity with a managed connector catalog or a verified third-party service connection. Public-beta access remains gated.

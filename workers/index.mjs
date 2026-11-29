const pendingApiResponse = Response.json(
  {
    error: "This API endpoint is not migrated to Cloudflare yet.",
    code: "API_MIGRATION_PENDING",
  },
  { status: 501, headers: { "Cache-Control": "no-store" } },
)

export default {
  async fetch(request, env) {
    const url = new URL(request.url)

    if (url.pathname === "/api/health" && request.method === "GET") {
      return Response.json(
        { status: "ok", runtime: "cloudflare-workers", apiMigration: "pending" },
        { headers: { "Cache-Control": "no-store" } },
      )
    }

    if (url.pathname.startsWith("/api/")) {
      return pendingApiResponse
    }

    return env.ASSETS.fetch(request)
  },
}

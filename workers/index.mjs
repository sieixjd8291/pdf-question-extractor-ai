const pendingApiPaths = new Set([
  "/api/analyze-page",
  "/api/detect-chapter-title",
  "/api/transcribe-handwriting",
  "/api/latex-compile",
  "/api/latex-repair",
])

function apiJson(request, body, status = 200, allow) {
  const headers = new Headers({
    "Cache-Control": "no-store",
    "Content-Type": "application/json",
    "X-Content-Type-Options": "nosniff",
    "Referrer-Policy": "strict-origin-when-cross-origin",
    "Strict-Transport-Security": "max-age=63072000",
  })
  if (allow) headers.set("Allow", allow)
  return new Response(request.method === "HEAD" ? null : JSON.stringify(body), { status, headers })
}

function handleApi(request, path) {
  if (path === "/api/health") {
    if (request.method !== "GET" && request.method !== "HEAD") {
      return apiJson(request, { error: "Method not allowed." }, 405, "GET, HEAD")
    }
    return apiJson(request, { status: "ok", runtime: "cloudflare-workers", apiMigration: "pending" })
  }

  if (!pendingApiPaths.has(path)) {
    return apiJson(request, { error: "API route not found." }, 404)
  }
  if (request.method !== "POST") {
    return apiJson(request, { error: "Method not allowed." }, 405, "POST")
  }
  return apiJson(request, {
    error: "This API endpoint is not migrated to Cloudflare yet.",
    code: "API_MIGRATION_PENDING",
  }, 501)
}

export default {
  async fetch(request, env) {
    const { pathname } = new URL(request.url)
    if (pathname === "/api" || pathname.startsWith("/api/")) {
      return handleApi(request, pathname)
    }
    return env.ASSETS.fetch(request)
  },
}

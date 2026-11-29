import { handleGemini, hasGeminiRoute } from "./gemini.mjs"
import { handleLatexCompile, handleLatexRepair, publicCompilersAllowed } from "./latex.mjs"

function securityHeaders(extra = {}) {
  return new Headers({
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
    "Referrer-Policy": "strict-origin-when-cross-origin",
    "Strict-Transport-Security": "max-age=63072000",
    ...extra,
  })
}

function apiJson(request, body, status = 200, allow, model) {
  const headers = securityHeaders({ "Content-Type": "application/json" })
  if (allow) headers.set("Allow", allow)
  if (model) headers.set("X-Gemini-Model-Used", model)
  return new Response(request.method === "HEAD" ? null : JSON.stringify(body), { status, headers })
}

function resolvePublicSupabaseEnv(env) {
  const url = String(
    env?.VITE_SUPABASE_URL || env?.NEXT_PUBLIC_SUPABASE_URL || env?.SUPABASE_URL || "",
  ).trim()
  const anonKey = String(
    env?.VITE_SUPABASE_ANON_KEY || env?.NEXT_PUBLIC_SUPABASE_ANON_KEY || env?.SUPABASE_ANON_KEY || "",
  ).trim()
  return { url, anonKey }
}

function handleEnvScript(request, env) {
  if (request.method !== "GET" && request.method !== "HEAD") {
    return apiJson(request, { error: "Method not allowed." }, 405, "GET, HEAD")
  }
  const { url, anonKey } = resolvePublicSupabaseEnv(env)
  const payload = {}
  if (url) payload.VITE_SUPABASE_URL = url
  if (anonKey) payload.VITE_SUPABASE_ANON_KEY = anonKey
  const serialized = JSON.stringify(payload).replace(/</g, "\\u003c")
  const body = `window.__PDF_STUDIO_ENV__=Object.assign({},window.__PDF_STUDIO_ENV__,${serialized});\n`
  const headers = securityHeaders({
    "Content-Type": "application/javascript; charset=utf-8",
  })
  return new Response(request.method === "HEAD" ? null : body, { status: 200, headers })
}

async function handleApi(request, path, env) {
  if (path === "/api/env.js") {
    return handleEnvScript(request, env)
  }
  if (path === "/api/health") {
    if (request.method !== "GET" && request.method !== "HEAD") {
      return apiJson(request, { error: "Method not allowed." }, 405, "GET, HEAD")
    }
    return apiJson(request, {
      status: "ok",
      runtime: "cloudflare-workers",
      compilerConfigured: Boolean(env?.LATEX_COMPILER_URL?.trim()),
      publicCompilersAllowed: publicCompilersAllowed(env),
      geminiKeyConfigured: Boolean((env?.GEMINI_API_KEY || env?.GOOGLE_GENERATIVE_AI_API_KEY)?.trim()),
    })
  }

  const geminiRoute = hasGeminiRoute(path)
  const latexRoute = path === "/api/latex-compile" || path === "/api/latex-repair"
  if (!geminiRoute && !latexRoute) {
    return apiJson(request, { error: "API route not found." }, 404)
  }
  if (request.method !== "POST") {
    return apiJson(request, { error: "Method not allowed." }, 405, "POST")
  }

  if (geminiRoute) {
    const { body, status, model } = await handleGemini(request, path, env)
    return apiJson(request, body, status, undefined, model)
  }

  if (path === "/api/latex-compile") {
    const outcome = await handleLatexCompile(request, env)
    if (outcome.status === 200 && outcome.pdf) {
      const headers = securityHeaders({ "Content-Type": "application/pdf" })
      if (outcome.engine) headers.set("X-LaTeX-Engine", outcome.engine)
      if (outcome.via) headers.set("X-LaTeX-Compiler-Via", outcome.via)
      return new Response(outcome.pdf, { status: 200, headers })
    }
    return apiJson(request, outcome.json || { error: "LaTeX compilation failed." }, outcome.status)
  }

  const { body, status } = await handleLatexRepair(request, env)
  return apiJson(request, body, status)
}

export default {
  async fetch(request, env) {
    const { pathname } = new URL(request.url)
    if (pathname === "/api" || pathname.startsWith("/api/")) {
      try {
        return await handleApi(request, pathname, env)
      } catch {
        return apiJson(request, { error: "Unexpected Worker error. Please try again." }, 500)
      }
    }
    return env.ASSETS.fetch(request)
  },
}

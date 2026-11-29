const geminiUrl = "https://generativelanguage.googleapis.com/v1beta/models/"
const defaultModels = [
  "gemini-3.5-flash-lite",
  "gemini-3.1-flash-lite-preview",
  "gemini-2.5-flash-lite",
  "gemini-2.5-flash",
]
const maxBodyBytes = 2 * 1024 * 1024

export class GeminiError extends Error {
  constructor(status, message) {
    super(message)
    this.status = status
  }
}

export function resolveGeminiKey(request, env) {
  const fromHeader = request.headers.get("x-gemini-api-key")?.trim()
  if (fromHeader) return fromHeader
  const fromEnv = (env?.GEMINI_API_KEY || env?.GOOGLE_GENERATIVE_AI_API_KEY)?.trim()
  return fromEnv || ""
}

export function geminiModelChain(env) {
  const primary = env?.GEMINI_PRIMARY_MODEL?.trim()
  const chain = []
  if (primary) chain.push(primary)
  for (const model of defaultModels) {
    if (!chain.includes(model)) chain.push(model)
  }
  return chain
}

const string = { type: "STRING" }
const number = { type: "NUMBER" }
const integer = { type: "INTEGER" }
const boolean = { type: "BOOLEAN" }
const array = (items) => ({ type: "ARRAY", items })
const object = (properties, required) => ({ type: "OBJECT", properties, required })

const analysisSchema = object({
  page_number: integer,
  detected_layout: string,
  questions: array(object({
    question_number_raw: string,
    normalized_index: integer,
    title_summary: string,
    box_2d: { ...array(integer), minItems: 4, maxItems: 4 },
    has_diagram: boolean,
    diagram_types: array(string),
    confidence: number,
    sub_parts_detected: array(string),
    is_continuation_from_previous_page: boolean,
    continues_to_next_page: boolean,
    warnings: array(string),
  }, ["question_number_raw", "title_summary", "box_2d", "has_diagram", "confidence"])),
  page_warnings: array(string),
  page_quality_score: number,
}, ["page_number", "questions"])

const chapterSchema = object({
  chapter_title: string,
  is_chapter_opener: boolean,
  confidence: number,
}, ["chapter_title"])

const handwritingSchema = object({ lines: array(string) }, ["lines"])

function imagePart(image, defaultMime) {
  if (typeof image !== "string" || image === "") {
    throw new GeminiError(400, "Missing imageData in request body")
  }
  const prefix = /^data:(image\/(?:png|jpeg|webp));base64,/.exec(image)
  const data = prefix ? image.slice(prefix[0].length) : image
  if (!data || /[^A-Za-z0-9+/=]/.test(data)) {
    throw new GeminiError(400, "imageData must contain a base64-encoded JPEG, PNG, or WebP image.")
  }
  return { inlineData: { mimeType: prefix?.[1] ?? defaultMime, data } }
}

function fragment(value, limit) {
  if (typeof value !== "string" || !value) return ""
  return JSON.stringify(value.slice(0, limit))
}

function analyzePage(body) {
  const page = Number.isSafeInteger(body.pageNumber) ? body.pageNumber : 1
  const total = Number.isSafeInteger(body.totalPages) ? body.totalPages : 1
  const layout = fragment(body.columnLayout, 60) || "auto"
  const text = fragment(body.pageText, 1000)
  return {
    schema: analysisSchema,
    parts: [imagePart(body.imageData, "image/jpeg"), { text: `Analyze page ${page} of ${total} of an exam or worksheet. Layout hint: ${layout}. Extracted text fragment: ${text || "none"}.
Return every numbered question as a separate entry, in reading order. Never group numbered questions. Include subparts (a), (b), and (c) and any formulas, tables, or diagrams belonging to the question. Start each box at its number line and end before the next question. Exclude headers, institutional names, banners, page numbers, watermarks, and scanner borders. Use tight bounding boxes [ymin, xmin, ymax, xmax] on a normalized 0–1000 scale. Report confidence between 0 and 1, a short title summary, diagram presence, and continuation across pages when visible.` }],
    normalize(result) {
      if (!Number.isSafeInteger(result.page_number) || !Array.isArray(result.questions)) return null
      return result
    },
  }
}

function detectChapterTitle(body) {
  if (!Number.isSafeInteger(body.pageNumber)) throw new GeminiError(400, "Missing pageNumber in request body")
  const suffix = Number.isSafeInteger(body.chapterIndex) ? ` (Chapter #${body.chapterIndex})` : ""
  const pageText = fragment(body.pageText, 1500)
  const parts = []
  if (body.imageData !== undefined && body.imageData !== "" && body.imageData !== null) {
    parts.push(imagePart(body.imageData, "image/jpeg"))
  }
  parts.push({ text: `You are a specialized, high-speed book structural analyzer.
Analyze Page ${body.pageNumber} of this book, which is designated as the STARTING / OPENING PAGE of a chapter or section${suffix}.
${pageText ? `Extracted Page Text Fragment: ${pageText}` : ""}

Extract the clean, formal chapter or unit title (under 80 characters) as JSON.` })
  return {
    schema: chapterSchema,
    parts,
    normalize: (result) => typeof result.chapter_title === "string" ? result : null,
  }
}

function transcribeHandwriting(body) {
  return {
    schema: handwritingSchema,
    parts: [imagePart(body.imageData, "image/png"), { text: `Transcribe the handwriting or glyph sheet in this image EXACTLY, character by character.
Return one string per visual row, top to bottom, in the exact order they appear. Ignore printed headers, category titles, and printed cell guide labels. Preserve case, digits, punctuation, and single Unicode symbols. Separate words or grid cells with a single space.` }],
    config: { temperature: 0, maxOutputTokens: 4096 },
    timeoutMs: 10_000,
    normalize(result) {
      if (!Array.isArray(result.lines)) return null
      const lines = result.lines.slice(0, 80).flatMap((row) => {
        const value = typeof row === "string" ? row : row?.text
        const text = typeof value === "string" ? value.trim().replace(/\s+/g, " ") : ""
        return text ? [{ text, chars: [] }] : []
      })
      return { lines }
    },
  }
}

const routes = new Map([
  ["/api/analyze-page", analyzePage],
  ["/api/detect-chapter-title", detectChapterTitle],
  ["/api/transcribe-handwriting", transcribeHandwriting],
])

export function hasGeminiRoute(path) {
  return routes.has(path)
}

export async function readJsonBody(request, limitBytes = maxBodyBytes, limitLabel = "2 MiB") {
  const contentType = request.headers.get("Content-Type")?.split(";", 1)[0].trim().toLowerCase()
  if (contentType !== "application/json") throw new GeminiError(415, "Expected an application/json request body.")
  const tooLarge = () => new GeminiError(413, `Request exceeds ${limitLabel}. Reduce the payload size and try again.`)
  if (Number(request.headers.get("Content-Length")) > limitBytes) throw tooLarge()
  if (!request.body) throw new GeminiError(400, "Missing JSON request body.")

  const reader = request.body.getReader()
  const decoder = new TextDecoder("utf-8", { fatal: true })
  let length = 0
  let text = ""
  try {
    for (;;) {
      const { value, done } = await reader.read()
      if (done) break
      length += value.byteLength
      if (length > limitBytes) {
        void reader.cancel().catch(() => {})
        throw tooLarge()
      }
      text += decoder.decode(value, { stream: true })
    }
    const body = JSON.parse(text + decoder.decode())
    if (!body || typeof body !== "object" || Array.isArray(body)) throw new Error()
    return body
  } catch (error) {
    if (error instanceof GeminiError) throw error
    throw new GeminiError(400, "Expected a valid JSON object.")
  } finally {
    reader.releaseLock()
  }
}

export async function generateGeminiJson(apiKey, env, { parts, schema, config, systemInstruction, timeoutMs = 20_000, normalize, modelOffset = 0 }) {
  const models = geminiModelChain(env)
  const startIndex = Math.min(Math.max(0, modelOffset), Math.max(0, models.length - 1))
  const candidates = models.slice(startIndex)
  const signal = AbortSignal.timeout(timeoutMs)

  for (let i = 0; i < candidates.length; i++) {
    const model = candidates[i]
    const generationConfig = {
      responseMimeType: "application/json",
      responseSchema: schema,
      maxOutputTokens: 8192,
      ...(model.startsWith("gemini-3") ? { thinkingConfig: { thinkingLevel: "MINIMAL" } } : {}),
      ...config,
    }
    const payload = {
      contents: [{ role: "user", parts }],
      generationConfig,
    }
    if (systemInstruction) {
      payload.systemInstruction = { parts: [{ text: systemInstruction }] }
    }

    let upstream
    try {
      upstream = await fetch(`${geminiUrl}${encodeURIComponent(model)}:generateContent`, {
        method: "POST",
        headers: { "Content-Type": "application/json", "x-goog-api-key": apiKey },
        body: JSON.stringify(payload),
        redirect: "error",
        signal,
      })
    } catch {
      if (signal.aborted) throw new GeminiError(504, "Gemini timed out. Try again.")
      continue
    }
    if (!upstream.ok) {
      void upstream.body?.cancel().catch(() => {})
      if (upstream.status === 429) {
        if (i + 1 < candidates.length) continue
        throw new GeminiError(429, "Gemini quota reached. Check the project quota in Google AI Studio or try again later.")
      }
      if (upstream.status === 404 || upstream.status >= 500) continue
      if (upstream.status === 401 || upstream.status === 403) {
        throw new GeminiError(401, "Gemini rejected the API key. Check your key in Settings or Cloudflare Secrets.")
      }
      throw new GeminiError(502, "Gemini rejected the request. Check the API key and request in Settings.")
    }
    try {
      const data = await upstream.json()
      const answer = data?.candidates?.[0]?.content?.parts
        ?.filter((part) => !part.thought && typeof part.text === "string")
        .map((part) => part.text).join("").trim()
      const cleaned = answer?.replace(/^```(?:json)?\s*|\s*```$/gi, "") ?? ""
      let parsed = null
      try {
        parsed = JSON.parse(cleaned)
      } catch {
        const start = cleaned.indexOf("{")
        const end = cleaned.lastIndexOf("}")
        if (start >= 0 && end > start) parsed = JSON.parse(cleaned.slice(start, end + 1))
      }
      const result = parsed && typeof parsed === "object" && !Array.isArray(parsed) ? normalize(parsed) : null
      if (result) return { body: result, model, modelOffset: startIndex + i }
    } catch {
      if (signal.aborted) throw new GeminiError(504, "Gemini timed out. Try again.")
    }
    if (i + 1 < candidates.length) continue
    throw new GeminiError(502, "Gemini did not return the expected JSON response.")
  }
  throw new GeminiError(502, "Gemini is unavailable. Try again later.")
}

export async function handleGemini(request, path, env) {
  try {
    const key = resolveGeminiKey(request, env)
    if (!key) {
      throw new GeminiError(401, "Add your Gemini API key in Settings (or set GEMINI_API_KEY in Cloudflare Worker Secrets) to use this feature.")
    }
    const spec = routes.get(path)(await readJsonBody(request, maxBodyBytes, "2 MiB"))
    const { body, model } = await generateGeminiJson(key, env, spec)
    return { body, status: 200, model }
  } catch (error) {
    if (error instanceof GeminiError) return { body: { error: error.message }, status: error.status }
    throw error
  }
}

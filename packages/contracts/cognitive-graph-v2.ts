export const GRAPH_EMBEDDING_AVAILABILITIES = [
  "unchecked", "available", "unsupported", "notConfigured", "invalidCredential", "unavailable", "unreachable",
] as const;
export type GraphEmbeddingAvailability = (typeof GRAPH_EMBEDDING_AVAILABILITIES)[number];
export type GraphEmbeddingMode = "local" | "cloud";

export interface GraphEmbeddingOption {
  id: string;
  provider: string;
  model: string;
  label: string;
  revision: string | null;
  dimensions: number;
  mode: GraphEmbeddingMode;
  availability: GraphEmbeddingAvailability;
  /** The executable and model are included in the app bundle. */
  bundled?: boolean;
}

export interface GraphEmbeddingSelection {
  optionId: string;
  confirmed: boolean;
  cloudConsent: boolean;
}

export interface ProjectEmbedding {
  identity: {
    provider: string;
    model: string;
    revision: string | null;
    dimensions: number;
    distanceMetric: "cosine";
    inputTemplate: string;
    mode: GraphEmbeddingMode;
    selectedAt: string;
  };
  availability: GraphEmbeddingAvailability;
  initialization: "pendingIndex" | "paused";
  cloudConsent: boolean;
}

export function isGraphEmbeddingAvailability(value: unknown): value is GraphEmbeddingAvailability {
  return GRAPH_EMBEDDING_AVAILABILITIES.some((status) => status === value);
}

function isEmbeddingModel(value: unknown): value is Pick<GraphEmbeddingOption, "provider" | "model" | "revision" | "dimensions" | "mode"> {
  if (value === null || typeof value !== "object") return false;
  const model = value as Record<string, unknown>;
  return typeof model.provider === "string" && model.provider !== "" &&
    typeof model.model === "string" && model.model !== "" &&
    (model.revision === null || typeof model.revision === "string") &&
    typeof model.dimensions === "number" && Number.isInteger(model.dimensions) &&
    model.dimensions > 0 && model.dimensions <= 65_536 &&
    (model.mode === "local" || model.mode === "cloud");
}

export function isGraphEmbeddingOption(value: unknown): value is GraphEmbeddingOption {
  if (!isEmbeddingModel(value)) return false;
  const option = value as Partial<GraphEmbeddingOption>;
  return typeof option.id === "string" && option.id !== "" && typeof option.label === "string" &&
    isGraphEmbeddingAvailability(option.availability) && (option.bundled === undefined || typeof option.bundled === "boolean");
}

export function isProjectEmbedding(value: unknown): value is ProjectEmbedding {
  if (value === null || typeof value !== "object") return false;
  const config = value as Partial<ProjectEmbedding>;
  const identity = config.identity;
  return identity !== undefined && isEmbeddingModel(identity) && identity.distanceMetric === "cosine" &&
    typeof identity.inputTemplate === "string" && typeof identity.selectedAt === "string" &&
    isGraphEmbeddingAvailability(config.availability) &&
    (config.initialization === "pendingIndex" || config.initialization === "paused") &&
    typeof config.cloudConsent === "boolean" && (identity.mode === "cloud" || !config.cloudConsent);
}

/** P0 claim anchors use half-open UTF-8 byte offsets. Browser string slices use UTF-16 code units. */
export function utf8ClaimSpanToStringRange(text: string, start: number, end: number): [number, number] | null {
  const bytes = new TextEncoder().encode(text);
  if (!Number.isInteger(start) || !Number.isInteger(end) || start < 0 || end <= start || end > bytes.length) return null;
  const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });
  try {
    const prefix = decoder.decode(bytes.subarray(0, start)).length;
    return [prefix, prefix + decoder.decode(bytes.subarray(start, end)).length];
  } catch {
    return null;
  }
}

import { invoke } from "@tauri-apps/api/core";
import { t } from "@/i18n";

export type AiRiskLevel = "safe" | "caution" | "destructive";

export interface AiDraftResponse {
  command: string;
  explanation: string;
  risk: AiRiskLevel;
  model: string;
}

export interface AiProviderPreset {
  id: string;
  label: string;
  baseUrl: string;
  model: string;
  requiresKey: boolean;
}

export const AI_PROVIDER_PRESETS: AiProviderPreset[] = [
  {
    id: "openai",
    label: "OpenAI",
    baseUrl: "https://api.openai.com/v1",
    model: "gpt-4o-mini",
    requiresKey: true,
  },
  {
    id: "deepseek",
    label: "DeepSeek",
    baseUrl: "https://api.deepseek.com/v1",
    model: "deepseek-chat",
    requiresKey: true,
  },
  {
    id: "gemini",
    label: "Gemini",
    baseUrl: "https://generativelanguage.googleapis.com/v1beta/openai",
    model: "gemini-2.5-flash",
    requiresKey: true,
  },
  {
    id: "ollama",
    label: "Local Ollama",
    baseUrl: "http://127.0.0.1:11434/v1",
    model: "qwen2.5-coder:7b",
    requiresKey: false,
  },
];

export function getAiProviderLabel(preset: AiProviderPreset): string {
  if (preset.id === "ollama") {
    return t("ai.preset.ollama");
  }
  return preset.label;
}

export async function aiSetApiKey(apiKey: string | null): Promise<boolean> {
  return invoke<boolean>("ai_set_api_key", { apiKey });
}

export async function aiHasApiKey(): Promise<boolean> {
  return invoke<boolean>("ai_has_api_key");
}

export async function aiGenerateDraft(params: {
  baseUrl: string;
  model: string;
  prompt: string;
  osHint?: string | null;
  cwd?: string | null;
}): Promise<AiDraftResponse> {
  return invoke<AiDraftResponse>("ai_generate_draft", {
    baseUrl: params.baseUrl,
    model: params.model,
    prompt: params.prompt,
    osHint: params.osHint ?? null,
    cwd: params.cwd ?? null,
  });
}

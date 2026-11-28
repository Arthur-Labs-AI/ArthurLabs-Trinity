// Maintainer-side build step. The Mac App Store app includes both models at installation.
import { createHash } from "node:crypto";
import { createReadStream, createWriteStream } from "node:fs";
import { copyFile, mkdir, rename, rm } from "node:fs/promises";
import { dirname } from "node:path";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import { fileURLToPath } from "node:url";

async function checksum(file) {
  const hash = createHash("sha256");
  for await (const bytes of createReadStream(file)) hash.update(bytes);
  return hash.digest("hex");
}

async function stage(filename, digest, url, local) {
  const destination = fileURLToPath(new URL(`../src-tauri/target/store-models/${filename}`, import.meta.url));
  const cached = await checksum(destination).catch((error) => {
    if (error.code === "ENOENT") return null;
    throw error;
  });
  if (cached === digest) return;
  await mkdir(dirname(destination), { recursive: true });
  const temporary = `${destination}.${process.pid}.part`;
  try {
    if (local) {
      await copyFile(local, temporary);
    } else {
      const response = await fetch(url, { signal: AbortSignal.timeout(20 * 60 * 1000) });
      if (!response.ok || !response.body) throw new Error(`Could not fetch ${filename} (HTTP ${response.status}).`);
      await pipeline(Readable.fromWeb(response.body), createWriteStream(temporary, { flags: "wx" }));
    }
    if (await checksum(temporary) !== digest) throw new Error(`The checksum of ${filename} does not match the Apple build configuration.`);
    await rename(temporary, destination);
  } finally {
    await rm(temporary, { force: true });
  }
}

const qwenDigest = "06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439";
await Promise.all([
  stage("qwen3-embedding-0.6b.gguf", qwenDigest,
    `https://registry.ollama.ai/v2/library/qwen3-embedding/blobs/sha256:${qwenDigest}`,
    process.env.ARTHUR_MAC_EMBEDDING_WEIGHTS),
  stage("whisper-base-q5_1.bin", "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898",
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base-q5_1.bin",
    process.env.ARTHUR_MAC_WHISPER_WEIGHTS),
]);

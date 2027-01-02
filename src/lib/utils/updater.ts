export interface UpdateInfo {
  version: string;
  url: string;
  downloadUrl?: string;
  digest?: string;
}

const RELEASES_API = "https://api.github.com/repos/nicolausprima/plotway/releases/latest";
const RELEASES_PAGE = "https://github.com/nicolausprima/plotway/releases/latest";
const REPO_URL_PREFIX = "https://github.com/nicolausprima/plotway/";
const SHA256_DIGEST_RE = /^sha256:[0-9a-f]{64}$/i;

export function isSafePlotwayGithubUrl(url: string): boolean {
  if (!url.startsWith(REPO_URL_PREFIX)) return false;
  const lower = url.toLowerCase();
  if (lower.includes("..") || lower.includes("%2e") || lower.includes("%2f") || url.includes("\\")) {
    return false;
  }
  return true;
}

function parseSemver(raw: string): [number, number, number] | null {
  const cleaned = raw.trim().replace(/^v/i, "").split("-")[0];
  const parts = cleaned.split(".").map((p) => Number(p));
  if (parts.length < 2 || parts.some((n) => !Number.isFinite(n) || n < 0)) {
    return null;
  }
  return [parts[0] ?? 0, parts[1] ?? 0, parts[2] ?? 0];
}

export function isNewerVersion(latest: string, current: string): boolean {
  const a = parseSemver(latest);
  const b = parseSemver(current);
  if (!a || !b) return false;
  for (let i = 0; i < 3; i++) {
    if (a[i] > b[i]) return true;
    if (a[i] < b[i]) return false;
  }
  return false;
}

/**
 * Lightweight, zero-dependency GitHub Releases update check.
 * Fails silently when offline or rate-limited.
 */
export async function checkForUpdate(currentVersion: string): Promise<UpdateInfo | null> {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 5000);
  try {
    const res = await fetch(RELEASES_API, {
      headers: { Accept: "application/vnd.github+json" },
      signal: controller.signal,
    });
    if (!res.ok) return null;
    const data = (await res.json()) as {
      tag_name?: string;
      html_url?: string;
      assets?: Array<{
        name?: string;
        browser_download_url?: string;
        digest?: string;
      }>;
    };
    const tag = data.tag_name?.trim();
    if (!tag) return null;
    if (!isNewerVersion(tag, currentVersion)) return null;
    const version = tag.replace(/^v/i, "");
    const expectedName = `Plotway_${version}_x64-setup.exe`;
    const exeAsset = data.assets?.find((a) => a.name === expectedName);
    const rawDigest = exeAsset?.digest?.trim();
    const hasValidDigest = !!rawDigest && SHA256_DIGEST_RE.test(rawDigest);
    const digest = hasValidDigest ? rawDigest.slice("sha256:".length) : undefined;
    const downloadUrl =
      hasValidDigest && exeAsset?.browser_download_url
        ? exeAsset.browser_download_url
        : undefined;
    const safePageUrl =
      data.html_url && isSafePlotwayGithubUrl(data.html_url)
        ? data.html_url
        : RELEASES_PAGE;
    return {
      version,
      url: safePageUrl,
      ...(downloadUrl ? { downloadUrl } : {}),
      ...(digest ? { digest } : {}),
    };
  } catch {
    return null;
  } finally {
    clearTimeout(timer);
  }
}

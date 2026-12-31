(() => {
  const REPO = "nicolausprima/plotway";
  const RELEASE_API = `https://api.github.com/repos/${REPO}/releases/latest`;
  const RELEASES_ALL_API = `https://api.github.com/repos/${REPO}/releases?per_page=100`;
  const REPO_API = `https://api.github.com/repos/${REPO}`;

  // Sticky header elevation
  const header = document.querySelector(".site-header");
  const updateScroll = () => {
    if (header) {
      header.classList.toggle("scrolled", window.scrollY > 12);
    }
  };
  window.addEventListener("scroll", updateScroll, { passive: true });
  updateScroll();

  // Mobile nav toggle
  const navToggle = document.querySelector(".nav-toggle");
  const navLinks = document.querySelector(".nav-links");
  if (navToggle && navLinks) {
    navToggle.addEventListener("click", () => {
      const open = navLinks.classList.toggle("open");
      navToggle.setAttribute("aria-expanded", String(open));
    });
    navLinks.querySelectorAll("a").forEach((link) => {
      link.addEventListener("click", () => {
        navLinks.classList.remove("open");
        navToggle.setAttribute("aria-expanded", "false");
      });
    });
  }

  // Smooth scroll-reveal via IntersectionObserver
  const prefersReduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const reveals = document.querySelectorAll(".reveal");
  const animateCount = (el) => {
    const target = Number(el.dataset.count);
    if (!Number.isFinite(target)) return;
    const decimals = Number(el.dataset.decimals || "0");
    const prefix = el.dataset.prefix || "";
    const suffix = el.dataset.suffix || "";
    if (prefersReduced) {
      el.textContent = `${prefix}${target.toFixed(decimals)}${suffix}`;
      return;
    }
    const duration = 900;
    const start = performance.now();
    const tick = (now) => {
      const t = Math.min(1, (now - start) / duration);
      const eased = 1 - Math.pow(1 - t, 3);
      el.textContent = `${prefix}${(target * eased).toFixed(decimals)}${suffix}`;
      if (t < 1) requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  };

  if (prefersReduced || !("IntersectionObserver" in window)) {
    reveals.forEach((el) => el.classList.add("is-visible"));
    document.querySelectorAll("[data-count]").forEach(animateCount);
    document.querySelectorAll(".bench-fill").forEach((el) => {
      el.style.width = `${el.dataset.width || "0"}%`;
    });
  } else {
    const io = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (!entry.isIntersecting) return;
          entry.target.classList.add("is-visible");
          entry.target.querySelectorAll("[data-count]").forEach(animateCount);
          if (entry.target.matches("[data-count]")) animateCount(entry.target);
          entry.target.querySelectorAll(".bench-fill").forEach((fill) => {
            fill.style.width = `${fill.dataset.width || "0"}%`;
          });
          io.unobserve(entry.target);
        });
      },
      { threshold: 0.14 }
    );
    reveals.forEach((el) => io.observe(el));
    document.querySelectorAll("[data-count]").forEach((el) => {
      if (!el.closest(".reveal")) io.observe(el);
    });
  }

  // Copy-to-clipboard buttons
  document.querySelectorAll(".code-box").forEach((box) => {
    const btn = box.querySelector(".copy-btn");
    const code = box.querySelector("code");
    if (!btn || !code) return;
    btn.addEventListener("click", async () => {
      const text = code.innerText.trim();
      try {
        await navigator.clipboard.writeText(text);
        btn.textContent = "Copied";
        btn.classList.add("copied");
        setTimeout(() => {
          btn.textContent = "Copy";
          btn.classList.remove("copied");
        }, 1600);
      } catch {
        btn.textContent = "Failed";
        setTimeout(() => (btn.textContent = "Copy"), 1600);
      }
    });
  });

  // Quick start tabs
  document.querySelectorAll("[data-tabs]").forEach((root) => {
    const tabs = [...root.querySelectorAll('[role="tab"]')];
    const panels = [...root.querySelectorAll('[role="tabpanel"]')];
    tabs.forEach((tab) => {
      tab.addEventListener("click", () => {
        const targetId = tab.getAttribute("aria-controls");
        tabs.forEach((t) => t.setAttribute("aria-selected", String(t === tab)));
        panels.forEach((p) => {
          p.hidden = p.id !== targetId;
        });
      });
    });
  });

  // Live GitHub release & repo stats (graceful fallback to verified v0.5.0 values)
  const formatMiB = (bytes) => `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;

  async function hydrateGitHub() {
    try {
      const [relRes, allRelRes, repoRes] = await Promise.all([
        fetch(RELEASE_API, { headers: { Accept: "application/vnd.github+json" } }),
        fetch(RELEASES_ALL_API, { headers: { Accept: "application/vnd.github+json" } }),
        fetch(REPO_API, { headers: { Accept: "application/vnd.github+json" } }),
      ]);

      if (relRes.ok) {
        const rel = await relRes.json();
        const tag = rel.tag_name || "v0.5.0";
        const asset = (rel.assets || []).find((a) => a.name && a.name.endsWith(".exe"));
        const dlUrl = asset?.browser_download_url || rel.html_url || `https://github.com/${REPO}/releases/latest`;
        const sizeLabel = asset?.size ? formatMiB(asset.size) : "18.88 MiB";

        document.querySelectorAll("[data-gh-version]").forEach((el) => {
          el.textContent = tag;
        });
        document.querySelectorAll("[data-gh-size]").forEach((el) => {
          el.textContent = sizeLabel;
        });
        document.querySelectorAll("[data-gh-download]").forEach((el) => {
          el.setAttribute("href", dlUrl);
        });
        document.querySelectorAll("[data-gh-release-url]").forEach((el) => {
          el.setAttribute("href", rel.html_url || dlUrl);
        });
        if (asset?.name) {
          document.querySelectorAll("[data-gh-asset-name]").forEach((el) => {
            el.textContent = asset.name;
          });
        }
      }

      if (allRelRes.ok) {
        const releases = await allRelRes.json();
        if (Array.isArray(releases)) {
          const totalDownloads = releases.reduce((sum, r) => {
            if (r?.draft) return sum;
            const exeSum = (r.assets || []).reduce((acc, a) => {
              if (a?.name && a.name.endsWith(".exe") && typeof a.download_count === "number") {
                return acc + a.download_count;
              }
              return acc;
            }, 0);
            return sum + exeSum;
          }, 0);
          document.querySelectorAll("[data-gh-downloads]").forEach((el) => {
            el.textContent = `${totalDownloads.toLocaleString("en-US")} downloads`;
          });
        }
      }

      if (repoRes.ok) {
        const repo = await repoRes.json();
        if (typeof repo.stargazers_count === "number") {
          document.querySelectorAll("[data-gh-stars]").forEach((el) => {
            el.textContent = `${repo.stargazers_count.toLocaleString("en-US")} stars`;
          });
        }
      }
    } catch {
      // Keep verified static v0.5.0 fallback values silently when offline.
    }
  }

  hydrateGitHub();
})();

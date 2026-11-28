const counts = {
  all: {
    datasets_reviewed: "Datasets reviewed",
    assets_reviewed: "Assets reviewed",
    human_verified_findings: "Human-verified findings",
    published_findings: "Published findings",
    audit_bundles_published: "Published audit bundles",
  },
  sorrel: {
    dandisets_reviewed: "Dandisets reviewed",
    assets_opened: "Assets opened",
    assets_total: "Total assets",
    human_verified_findings: "Human-verified findings",
    published_findings: "Published findings",
    units_corrected: "Units corrected",
    republished_fixes: "Republished fixes",
  },
  phemus: {
    audit_bundles_published: "Published audit bundles",
    metric_tables_verified: "Metric tables verified",
  },
};
const positive = value => Number.isFinite(value) && value > 0;
const nonNegative = value => Number.isFinite(value) && value >= 0;
const object = value => value !== null && typeof value === "object" && !Array.isArray(value);
const number = new Intl.NumberFormat();

function node(tag, className, text) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (text !== undefined) element.textContent = text;
  return element;
}

function itemUrl(value) {
  if (typeof value !== "string" || /[\\\s]/u.test(value)) return null;
  if (!/^https?:\/\/[^/?#]|^\/(?!\/)/iu.test(value)) return null;
  try {
    const url = new URL(value, location.origin);
    return ["https:", "http:"].includes(url.protocol) && !url.username && !url.password ? url.href : null;
  } catch {
    return null;
  }
}

function setup(host) {
  const { endpoint, wsEndpoint, snapshotUrl, track, maxItems } = host.dataset;
  const pending = host.querySelector(".pp-nexus-pending");
  const live = host.querySelector(".pp-nexus-live");
  const lifecycle = new AbortController();
  let connection, socket, timer;

  function showPending() {
    live.hidden = true;
    live.replaceChildren();
    pending.hidden = false;
  }

  function render(data) {
    if (!object(data) || data.schema_version !== 1
      || typeof data.generated_at !== "string" || !data.generated_at.trim()
      || !object(data.portfolio) || !object(data.tracks)
      || !object(data.tracks.sorrel) || !object(data.tracks.phemus)
      || !nonNegative(data.tracks.sorrel.published_count)
      || !nonNegative(data.tracks.phemus.published_count)
      || !Array.isArray(data.recent)) {
      throw new Error("Malformed highlights payload");
    }
    const selected = track === "all" ? data.portfolio : data.tracks[track];
    const recent = data.recent.filter(item => {
      if (!object(item) || typeof item.title !== "string" || !item.title.trim()
        || !["sorrel", "phemus"].includes(item.track)
        || !positive(data.tracks[item.track].published_count)) {
        throw new Error("Malformed highlights payload");
      }
      return track === "all" || item.track === track;
    });
    const published = track === "all"
      ? ["sorrel", "phemus"].some(name => positive(data.tracks[name].published_count))
        || positive(selected.published_findings) || positive(selected.audit_bundles_published)
      : positive(selected.published_count);
    if (!published) {
      showPending();
      return;
    }

    const metrics = node("dl", "pp-nexus-metrics");
    const entries = Object.entries(counts[track]);
    if (track !== "all") entries.unshift(["published_count", "Published"]);
    for (const [key, label] of entries) {
      if (!positive(selected?.[key])) continue;
      const group = node("div", "pp-nexus-metric");
      group.append(node("dt", "", label), node("dd", "", number.format(selected[key])));
      metrics.append(group);
    }
    const list = node("ul", "pp-nexus-recent");
    for (const item of recent.slice(0, Number(maxItems))) {
      const card = node("li", "pp-nexus-card");
      const href = itemUrl(item.url);
      const title = node(href ? "a" : "strong", "", item.title);
      if (href) title.href = href;
      card.append(node("p", "pp-nexus-track", item.track), title);
      if (item.human_verified === true) card.append(node("p", "pp-nexus-verified", "Human verified"));
      if (Array.isArray(item.tags)) {
        const tags = node("ul", "pp-nexus-tags");
        for (const tag of item.tags) if (typeof tag === "string") tags.append(node("li", "", tag));
        if (tags.childElementCount) card.append(tags);
      }
      list.append(card);
    }
    const content = [metrics, list].filter(element => element.childElementCount);
    if (!content.length) {
      showPending();
      return;
    }
    live.replaceChildren(...content);
    pending.hidden = true;
    live.hidden = false;
  }

  async function fetchHighlights(signal) {
    for (const url of [endpoint, snapshotUrl]) {
      if (signal.aborted) return;
      if (!url) continue;
      const request = new AbortController();
      const abort = () => request.abort();
      signal.addEventListener("abort", abort, { once: true });
      const timeout = setTimeout(abort, 5000);
      try {
        const response = await fetch(url, { credentials: "omit", headers: { Accept: "application/json" }, signal: request.signal });
        if (!response.ok) {
          request.abort();
          continue;
        }
        const data = await response.json();
        if (request.signal.aborted) continue;
        render(data);
        return;
      } catch {
        request.abort();
        // An unreachable endpoint or unsupported schema can still have a public snapshot.
      } finally {
        clearTimeout(timeout);
        signal.removeEventListener("abort", abort);
      }
    }
    if (!signal.aborted) showPending();
  }

  function closeSocket() {
    clearTimeout(timer);
    if (!socket) return;
    const active = socket;
    socket = undefined;
    active.close();
  }

  function stop() {
    connection?.abort();
    connection = undefined;
    closeSocket();
    showPending();
  }

  function start() {
    if (document.hidden || connection || navigator.onLine === false) return;
    connection = new AbortController();
    const { signal } = connection;
    if (wsEndpoint && typeof WebSocket === "function") {
      try {
        const url = wsEndpoint.startsWith("/") ? new URL(wsEndpoint, window.location.href) : new URL(wsEndpoint);
        if (url.protocol === "https:") url.protocol = "wss:";
        if (url.protocol === "http:") url.protocol = "ws:";
        url.searchParams.set("format", "json");
        const active = new WebSocket(url);
        socket = active;
        const fallback = () => {
          if (signal.aborted || socket !== active) return;
          closeSocket();
          showPending();
          fetchHighlights(signal);
        };
        timer = setTimeout(fallback, 5000);
        active.addEventListener("error", fallback);
        active.addEventListener("close", fallback);
        active.addEventListener("message", event => {
          if (signal.aborted || socket !== active) return;
          try {
            render(JSON.parse(event.data));
            clearTimeout(timer);
          } catch {
            fallback();
          }
        });
        return;
      } catch {
        // Fall through to the public HTTP endpoint.
      }
    }
    fetchHighlights(signal);
  }

  const options = { signal: lifecycle.signal };
  document.addEventListener("visibilitychange", () => document.hidden ? stop() : start(), options);
  window.addEventListener("online", start, options);
  window.addEventListener("offline", stop, options);
  window.addEventListener("pagehide", () => {
    stop();
    lifecycle.abort();
  }, { once: true });
  start();
}

function initialize() {
  document.querySelectorAll("[data-plinth-nexus-highlights]").forEach(setup);
}
initialize();
window.addEventListener("pageshow", event => {
  if (event.persisted) initialize();
});

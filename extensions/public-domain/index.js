// Built-in Public Domain sample for the Marquee QuickJS host.
// Pure data: no network access is required or attempted.

const NIGHT_ITEM = {
  id: "public-domain:night-of-the-living-dead-1968",
  title: "Night of the Living Dead",
  year: 1968,
  kind: "movie",
  overview:
    "George A. Romero's 1968 feature, streamed from the Internet Archive under its Public Domain Mark.",
  runtimeSec: 5717,
  artworkUrl:
    "https://archive.org/services/img/night-of-the-living-dead-1968_202508",
  licenseLabel: "Public domain in the United States - Public Domain Mark 1.0",
  licenseUrl: "https://creativecommons.org/publicdomain/mark/1.0/",
  sourcePage:
    "https://archive.org/details/night-of-the-living-dead-1968_202508",
  streamUrl:
    "https://archive.org/download/night-of-the-living-dead-1968_202508/Night%20of%20the%20Living%20Dead%201968.mp4",
  sourceName: "Internet Archive"
};

const SINTEL_ITEM = {
  id: "public-domain:sintel-trailer",
  title: "Sintel trailer",
  year: 2010,
  kind: "clip",
  overview:
    "The trailer for the Blender Foundation's open movie, used as a CC BY playback sample.",
  runtimeSec: 52,
  artworkUrl: "",
  licenseLabel: "CC BY 3.0 - Blender Foundation",
  licenseUrl: "https://creativecommons.org/licenses/by/3.0/",
  sourcePage: "https://media.w3.org/2010/05/sintel/",
  streamUrl: "https://media.w3.org/2010/05/sintel/trailer.mp4",
  sourceName: "W3C media examples"
};

const FLOWER_ITEM = {
  id: "public-domain:flower",
  title: "Flower",
  year: 0,
  kind: "clip",
  overview:
    "A short CC0 video from MDN Web Docs, kept as the smallest playback smoke source.",
  runtimeSec: 30,
  artworkUrl: "",
  licenseLabel: "CC0 1.0 - MDN Web Docs",
  licenseUrl: "https://creativecommons.org/publicdomain/zero/1.0/",
  sourcePage:
    "https://developer.mozilla.org/en-US/docs/Web/HTML/Element/video",
  streamUrl:
    "https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4",
  sourceName: "MDN Web Docs"
};

const ITEMS = [NIGHT_ITEM, SINTEL_ITEM, FLOWER_ITEM];

function publicItem(item) {
  return {
    id: item.id,
    title: item.title,
    year: item.year,
    kind: item.kind,
    overview: item.overview,
    runtimeSec: item.runtimeSec,
    artworkUrl: item.artworkUrl,
    licenseLabel: item.licenseLabel,
    licenseUrl: item.licenseUrl,
    sourcePage: item.sourcePage
  };
}

function itemById(id) {
  const wanted = String(id || "");
  return ITEMS.find((item) => item.id === wanted);
}

globalThis.marquee = {
  "catalog.list"() {
    return { items: ITEMS.map(publicItem) };
  },

  "catalog.search"(args) {
    const query = String((args && args.query) || "")
      .trim()
      .toLowerCase();
    const matches = query
      ? ITEMS.filter((item) =>
          [item.title, item.overview, item.sourceName, item.licenseLabel]
            .join(" ")
            .toLowerCase()
            .includes(query)
        )
      : ITEMS;
    return { items: matches.map(publicItem) };
  },

  "metadata.get"(args) {
    const item = itemById(args && args.id);
    if (!item) {
      const error = new Error("That item is not in the Public Domain catalogue.");
      error.code = "NOT_FOUND";
      throw error;
    }
    return publicItem(item);
  },

  "availability.list"() {
    return {
      items: ITEMS.map((item) => ({
        id: item.id,
        regions: ["US", "GB", "CA"],
        monetization: "free",
        provider: item.sourceName
      }))
    };
  },

  "stream.resolve"(args) {
    const item = itemById(args && args.id);
    if (!item) {
      const error = new Error("That item is not in the Public Domain catalogue.");
      error.code = "NOT_FOUND";
      throw error;
    }
    return {
      id: item.id,
      url: item.streamUrl,
      kind: "mp4",
      licenseLabel: item.licenseLabel,
      licenseUrl: item.licenseUrl,
      sourcePage: item.sourcePage,
      sourceName: item.sourceName
    };
  }
};

try {
  if (storage.get("announced") !== "1") {
    storage.set("announced", "1");
    log.info("Public Domain catalogue ready with 3 legal items.");
  }
} catch (error) {
  log.warn("The sample could not record its first-run notice.");
}

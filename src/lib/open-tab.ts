export interface ReservedTab {
  open(url: string): boolean;
  closeUnused(): void;
}

export function reserveTab(): ReservedTab | null {
  const tab = window.open("", "_blank");
  if (!tab) return null;
  tab.opener = null;
  let used = false;
  const closeUnused = (): void => {
    if (!used) tab.close();
  };
  return {
    open(url) {
      if (tab.closed) return false;
      try {
        const link = tab.document.createElement("a");
        link.href = url;
        link.rel = "noreferrer";
        tab.document.body.append(link);
        link.click();
        used = true;
      } catch {
        closeUnused();
      }
      return used;
    },
    closeUnused,
  };
}

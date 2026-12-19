import type { ShelfItem } from "../types";

export type DropZoneId = "columns" | "rows" | "filters" | "color" | "size" | "label";

export interface DragPayload {
  origin: "datapane" | "columns" | "rows" | "color" | "size" | "label" | "tooltip";
  index?: number;
  item: ShelfItem;
}

export interface PointerDragSnapshot {
  active: boolean;
  payload: DragPayload | null;
  x: number;
  y: number;
  hoverZone: DropZoneId | null;
}

type Listener = (snap: PointerDragSnapshot) => void;
type DropHandler = (zone: DropZoneId, payload: DragPayload) => void;

const DRAG_THRESHOLD_PX = 5;

let startX = 0;
let startY = 0;
let pendingPayload: DragPayload | null = null;
let snapshot: PointerDragSnapshot = {
  active: false,
  payload: null,
  x: 0,
  y: 0,
  hoverZone: null,
};

let onDropCallback: DropHandler | null = null;
const listeners = new Set<Listener>();
let listenersAttached = false;

function emit() {
  for (const fn of listeners) fn(snapshot);
}

function findDropZone(x: number, y: number): DropZoneId | null {
  const els = document.elementsFromPoint(x, y);
  for (const el of els) {
    if (el instanceof HTMLElement && el.dataset.dropZone) {
      return el.dataset.dropZone as DropZoneId;
    }
  }
  return null;
}

function handleMove(e: PointerEvent) {
  if (!pendingPayload) return;
  const dx = e.clientX - startX;
  const dy = e.clientY - startY;

  if (!snapshot.active) {
    if (Math.hypot(dx, dy) < DRAG_THRESHOLD_PX) return;
  }

  const hoverZone = findDropZone(e.clientX, e.clientY);
  snapshot = {
    active: true,
    payload: pendingPayload,
    x: e.clientX,
    y: e.clientY,
    hoverZone,
  };
  document.body.style.cursor = "grabbing";
  emit();
}

function handleUp(e: PointerEvent) {
  if (!pendingPayload) return;
  const wasActive = snapshot.active;
  const payload = pendingPayload;
  const zone = wasActive ? findDropZone(e.clientX, e.clientY) : null;

  pendingPayload = null;
  snapshot = { active: false, payload: null, x: 0, y: 0, hoverZone: null };
  document.body.style.cursor = "";
  emit();

  if (wasActive && zone && onDropCallback) {
    onDropCallback(zone, payload);
  }
}

function ensureWindowListeners() {
  if (listenersAttached || typeof window === "undefined") return;
  window.addEventListener("pointermove", handleMove);
  window.addEventListener("pointerup", handleUp);
  window.addEventListener("pointercancel", handleUp);
  listenersAttached = true;
}

export function subscribePointerDrag(fn: Listener): () => void {
  ensureWindowListeners();
  listeners.add(fn);
  fn(snapshot);
  return () => listeners.delete(fn);
}

export function registerDropHandler(fn: DropHandler) {
  onDropCallback = fn;
}

export function beginPointerDrag(e: PointerEvent, payload: DragPayload) {
  if (e.button !== 0) return;
  ensureWindowListeners();
  startX = e.clientX;
  startY = e.clientY;
  pendingPayload = payload;
  snapshot = {
    active: false,
    payload,
    x: e.clientX,
    y: e.clientY,
    hoverZone: null,
  };
}

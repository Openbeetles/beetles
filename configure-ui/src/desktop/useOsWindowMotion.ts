import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import type { OsDesktopPreset } from "../contexts/appPreferencesContext";
import type { DesktopWindowId } from "./windowTypes";

export interface OsWindowMotionResult {
  isMounted: boolean;
  isHiddenMinimized: boolean;
  isExiting: boolean;
  animationClassName: string;
  plateRef: RefObject<HTMLDivElement | null>;
  shellRef: RefObject<HTMLDivElement | null>;
}

function measureDockVector(windowId: DesktopWindowId, shellEl: HTMLElement | null) {
  if (!shellEl || typeof document === "undefined") {
    return { dx: 0, dy: 300, skew: 0 };
  }
  const winRect = shellEl.getBoundingClientRect();
  const winCx = winRect.left + winRect.width / 2;
  const winCy = winRect.top + winRect.height / 2;

  const dockTarget =
    document.querySelector<HTMLElement>(`[data-dock-app="${windowId}"]`) ??
    document.querySelector<HTMLElement>("[data-dock-container]");

  if (!dockTarget) {
    return { dx: 0, dy: Math.max(220, window.innerHeight - winCy - 28), skew: 0 };
  }

  const dockRect = dockTarget.getBoundingClientRect();
  const dockCx = dockRect.left + dockRect.width / 2;
  const dockCy = dockRect.top + dockRect.height / 2;
  const dx = Math.round(dockCx - winCx);
  const dy = Math.round(dockCy - winCy);
  const skew = Math.max(-14, Math.min(14, Math.round((dx / Math.max(320, window.innerWidth)) * -22)));
  return { dx, dy, skew };
}

export function useOsWindowMotion(
  windowId: DesktopWindowId,
  open: boolean,
  minimized: boolean,
  osPreset: OsDesktopPreset,
): OsWindowMotionResult {
  const shellRef = useRef<HTMLDivElement | null>(null);
  const plateRef = useRef<HTMLDivElement | null>(null);

  const [keepMounted, setKeepMounted] = useState<boolean>(open);
  const [minSettled, setMinSettled] = useState<boolean>(open && minimized);
  const [enterSettled, setEnterSettled] = useState<boolean>(false);
  const [wasMinimized, setWasMinimized] = useState<boolean>(minimized);

  const visible = open && !minimized;
  const isMounted = open || keepMounted;
  const isHiddenMinimized = open && minimized && minSettled;
  const isExiting = (!open && keepMounted) || (open && minimized && !minSettled);

  useLayoutEffect(() => {
    const plate = plateRef.current;
    const shell = shellRef.current;
    if (!plate || !shell || isHiddenMinimized) return;
    const { dx, dy, skew } = measureDockVector(windowId, shell);
    plate.style.setProperty("--dock-dx", `${dx}px`);
    plate.style.setProperty("--dock-dy", `${dy}px`);
    plate.style.setProperty("--genie-skew", `${skew}deg`);
  }, [windowId, open, minimized, osPreset, isHiddenMinimized]);

  useEffect(() => {
    if (visible) {
      const startId = window.setTimeout(() => {
        setKeepMounted(true);
        setMinSettled(false);
        setEnterSettled(false);
      }, 0);
      const enterMs = osPreset === "windows" ? 265 : osPreset === "ubuntu" ? 320 : 450;
      const doneId = window.setTimeout(() => {
        setEnterSettled(true);
      }, enterMs);
      return () => {
        window.clearTimeout(startId);
        window.clearTimeout(doneId);
      };
    }

    if (open && minimized) {
      const markId = window.setTimeout(() => {
        setWasMinimized(true);
        setEnterSettled(false);
      }, 0);
      const settleMs = osPreset === "windows" ? 220 : osPreset === "ubuntu" ? 255 : 385;
      const settleId = window.setTimeout(() => {
        setMinSettled(true);
      }, settleMs);
      return () => {
        window.clearTimeout(markId);
        window.clearTimeout(settleId);
      };
    }

    const closeMs = osPreset === "windows" ? 165 : 205;
    const closeId = window.setTimeout(() => {
      setKeepMounted(false);
      setMinSettled(false);
      setEnterSettled(false);
      setWasMinimized(false);
    }, closeMs);
    return () => window.clearTimeout(closeId);
  }, [visible, open, minimized, osPreset]);

  let animationClassName = "";
  if (!open) {
    animationClassName = `os-win-anim-${osPreset}-close`;
  } else if (minimized) {
    animationClassName = isHiddenMinimized ? "" : `os-win-anim-${osPreset}-minimize`;
  } else if (!enterSettled) {
    animationClassName = `os-win-anim-${osPreset}-${wasMinimized ? "restore" : "open"}`;
  }

  return {
    isMounted,
    isHiddenMinimized,
    isExiting,
    animationClassName,
    plateRef,
    shellRef,
  };
}

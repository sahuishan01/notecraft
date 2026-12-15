export interface NoteCraftAndroidBridge {
  openAppSettings: () => void;
  lockApp: () => void;
  reloadPage?: () => void;
  canLock?: () => boolean;
}

declare global {
  interface Window {
    NoteCraftAndroid?: NoteCraftAndroidBridge;
  }
}

export function getAndroidBridge(): NoteCraftAndroidBridge | null {
  if (typeof window === 'undefined') return null;
  const bridge = window.NoteCraftAndroid;
  return bridge && typeof bridge.openAppSettings === 'function' ? bridge : null;
}

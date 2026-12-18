export interface NoteCraftAndroidBridge {
  openAppSettings: () => void;
  lockApp: () => void;
  reloadPage?: () => void;
  canLock?: () => boolean;
  syncBubbleContext?: (payloadJson: string) => void;
  popOutBubble?: (itemId: string) => void;
}

declare global {
  interface Window {
    NoteCraftAndroid?: NoteCraftAndroidBridge;
    notecraftOpenItem?: (itemId: string) => void;
  }
}

export function getAndroidBridge(): NoteCraftAndroidBridge | null {
  if (typeof window === 'undefined') return null;
  const bridge = window.NoteCraftAndroid;
  return bridge && typeof bridge.openAppSettings === 'function' ? bridge : null;
}

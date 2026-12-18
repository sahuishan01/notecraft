import type { SVGProps } from 'react';

export type IconName =
  | 'menu'
  | 'search'
  | 'note'
  | 'board'
  | 'database'
  | 'daily'
  | 'backlinks'
  | 'share'
  | 'admin'
  | 'plugins'
  | 'sun'
  | 'moon'
  | 'plus'
  | 'trash'
  | 'check'
  | 'close'
  | 'copy'
  | 'signout'
  | 'panelRight'
  | 'panelLeft'
  | 'lock'
  | 'unlock'
  | 'settings'
  | 'upload'
  | 'download'
  | 'folder'
  | 'folderOpen'
  | 'workspace'
  | 'tag'
  | 'chevronRight'
  | 'organize'
  | 'bubble'
  | 'brand';

interface IconProps extends SVGProps<SVGSVGElement> {
  name: IconName | string;
  size?: number;
}

const KNOWN_ICONS: Set<string> = new Set([
  'menu',
  'search',
  'note',
  'board',
  'database',
  'daily',
  'backlinks',
  'share',
  'admin',
  'plugins',
  'sun',
  'moon',
  'plus',
  'trash',
  'check',
  'close',
  'copy',
  'signout',
  'panelRight',
  'panelLeft',
  'lock',
  'unlock',
  'settings',
  'upload',
  'download',
  'folder',
  'folderOpen',
  'workspace',
  'tag',
  'chevronRight',
  'organize',
  'bubble',
  'brand',
]);

export function Icon({ name, size = 16, ...rest }: IconProps) {
  if (!KNOWN_ICONS.has(name)) {
    return (
      <span aria-hidden="true" style={{ fontSize: `${size}px`, lineHeight: 1 }}>
        {name}
      </span>
    );
  }

  const common: SVGProps<SVGSVGElement> = {
    width: size,
    height: size,
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: 'currentColor',
    strokeWidth: 1.75,
    strokeLinecap: 'round',
    strokeLinejoin: 'round',
    'aria-hidden': true,
    ...rest,
  };

  switch (name as IconName) {
    case 'menu':
      return (
        <svg {...common}>
          <path d="M4 6h16M4 12h16M4 18h16" />
        </svg>
      );
    case 'search':
      return (
        <svg {...common}>
          <circle cx="11" cy="11" r="7" />
          <path d="m20 20-3.5-3.5" />
        </svg>
      );
    case 'note':
      return (
        <svg {...common}>
          <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
          <path d="M14 2v6h6M8 13h8M8 17h5" />
        </svg>
      );
    case 'board':
      return (
        <svg {...common}>
          <rect x="3" y="3" width="18" height="14" rx="2" />
          <path d="M8 21l4-4 4 4" />
        </svg>
      );
    case 'database':
      return (
        <svg {...common}>
          <rect x="3" y="4" width="18" height="16" rx="2" />
          <path d="M3 10h18M9 10v10" />
        </svg>
      );
    case 'daily':
      return (
        <svg {...common}>
          <rect x="3" y="4" width="18" height="18" rx="2" />
          <path d="M16 2v4M8 2v4M3 10h18" />
        </svg>
      );
    case 'backlinks':
      return (
        <svg {...common}>
          <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
          <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
        </svg>
      );
    case 'share':
      return (
        <svg {...common}>
          <circle cx="18" cy="5" r="3" />
          <circle cx="6" cy="12" r="3" />
          <circle cx="18" cy="19" r="3" />
          <path d="M8.59 13.51l6.83 3.98M15.41 6.51l-6.82 3.98" />
        </svg>
      );
    case 'admin':
      return (
        <svg {...common}>
          <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
          <circle cx="9" cy="7" r="4" />
          <path d="M22 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75" />
        </svg>
      );
    case 'plugins':
      return (
        <svg {...common}>
          <path d="M12 2v4M12 18v4M4.93 4.93l2.83 2.83M16.24 16.24l2.83 2.83M2 12h4M18 12h4" />
        </svg>
      );
    case 'sun':
      return (
        <svg {...common}>
          <circle cx="12" cy="12" r="4" />
          <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" />
        </svg>
      );
    case 'moon':
      return (
        <svg {...common}>
          <path d="M21 12.79A9 9 0 1 1 11.21 3a7 7 0 0 0 9.79 9.79z" />
        </svg>
      );
    case 'plus':
      return (
        <svg {...common}>
          <path d="M12 5v14M5 12h14" />
        </svg>
      );
    case 'trash':
      return (
        <svg {...common}>
          <path d="M3 6h18M8 6V4h8v2M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6" />
        </svg>
      );
    case 'check':
      return (
        <svg {...common}>
          <path d="M20 6L9 17l-5-5" />
        </svg>
      );
    case 'close':
      return (
        <svg {...common}>
          <path d="M18 6L6 18M6 6l12 12" />
        </svg>
      );
    case 'copy':
      return (
        <svg {...common}>
          <rect x="9" y="9" width="13" height="13" rx="2" />
          <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
        </svg>
      );
    case 'signout':
      return (
        <svg {...common}>
          <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9" />
        </svg>
      );
    case 'panelRight':
      return (
        <svg {...common}>
          <rect x="3" y="3" width="18" height="18" rx="2" />
          <path d="M15 3v18" />
        </svg>
      );
    case 'panelLeft':
      return (
        <svg {...common}>
          <rect x="3" y="3" width="18" height="18" rx="2" />
          <path d="M9 3v18" />
        </svg>
      );
    case 'lock':
      return (
        <svg {...common}>
          <rect x="3" y="11" width="18" height="11" rx="2" />
          <path d="M7 11V7a5 5 0 0 1 10 0v4" />
        </svg>
      );
    case 'unlock':
      return (
        <svg {...common}>
          <rect x="3" y="11" width="18" height="11" rx="2" />
          <path d="M7 11V7a5 5 0 0 1 9.9-1" />
        </svg>
      );
    case 'settings':
      return (
        <svg {...common}>
          <circle cx="12" cy="12" r="3" />
          <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.79 1.01 1.44 1.1H21a2 2 0 0 1 0 4h-.09c-.65.09-1.18.5-1.51 1.1Z" />
        </svg>
      );
    case 'upload':
      return (
        <svg {...common}>
          <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
          <path d="M17 8l-5-5-5 5M12 3v12" />
        </svg>
      );
    case 'download':
      return (
        <svg {...common}>
          <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
          <path d="M7 10l5 5 5-5M12 15V3" />
        </svg>
      );
    case 'folder':
      return (
        <svg {...common}>
          <path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z" />
        </svg>
      );
    case 'folderOpen':
      return (
        <svg {...common}>
          <path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2" />
        </svg>
      );
    case 'workspace':
      return (
        <svg {...common}>
          <path d="m12 3 9 4.5-9 4.5-9-4.5Z" />
          <path d="m3 12 9 4.5 9-4.5" />
          <path d="m3 16.5 9 4.5 9-4.5" />
        </svg>
      );
    case 'tag':
      return (
        <svg {...common}>
          <path d="M12 2H5a2 2 0 0 0-2 2v7l9.29 9.29a1 1 0 0 0 1.42 0l6.58-6.58a1 1 0 0 0 0-1.42Z" />
          <circle cx="7.5" cy="7.5" r="1.2" fill="currentColor" stroke="none" />
        </svg>
      );
    case 'chevronRight':
      return (
        <svg {...common}>
          <path d="m9 18 6-6-6-6" />
        </svg>
      );
    case 'organize':
      return (
        <svg {...common}>
          <path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M2 14h4M10 8h4M18 16h4" />
        </svg>
      );
    case 'bubble':
      return (
        <svg {...common}>
          <path d="M21 11.5a8.5 8.5 0 0 1-8.5 8.5c-1.45 0-2.82-.36-4.02-1L3 20.5l1.52-5.1A8.46 8.46 0 0 1 4 11.5a8.5 8.5 0 0 1 17 0Z" />
          <circle cx="17.5" cy="6.5" r="2.5" fill="currentColor" stroke="none" />
        </svg>
      );
    case 'brand':
      return (
        <svg
          width={size}
          height={size}
          viewBox="0 0 108 108"
          fill="none"
          aria-hidden="true"
          {...rest}
        >
          <rect x="8" y="8" width="92" height="92" rx="24" fill="#1D211F" />
          <path
            d="M33 37C33 34.79 34.79 33 37 33H61C63.21 33 65 34.79 65 37V73C65 75.21 63.21 77 61 77H37C34.79 77 33 75.21 33 73Z"
            fill="#4F7462"
          />
          <path
            d="M37 33C37 30.79 38.79 29 41 29H64L74 39V70C74 72.21 72.21 74 70 74H41C38.79 74 37 72.21 37 70Z"
            fill="#F4F1EA"
          />
          <path d="M64 29L74 39H66C64.9 39 64 38.1 64 37Z" fill="#84AC97" />
          <rect x="42.5" y="43" width="15" height="3" rx="1.5" fill="#1D211F" />
          <rect x="42.5" y="51" width="26" height="3" rx="1.5" fill="#4F7462" />
          <rect x="42.5" y="59" width="19" height="3" rx="1.5" fill="#4F7462" />
          <circle cx="69" cy="69" r="9.5" fill="#1D211F" />
          <path d="M69 61.5L71.1 66.9L76.5 69L71.1 71.1L69 76.5L66.9 71.1L61.5 69L66.9 66.9Z" fill="#84AC97" />
        </svg>
      );
  }
}

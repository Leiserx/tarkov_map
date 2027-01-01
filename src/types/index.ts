export interface MapBounds {
  /** [[xRight, zBottom], [xLeft, zTop]] 来自 tarkov.dev 元数据 */
  bounds: [[number, number], [number, number]];
  coordinateRotation: number;
}

export interface MapAffineCalibration {
  originX: number;
  originY: number;
  xFromX: number;
  xFromZ: number;
  yFromX: number;
  yFromZ: number;
  headingOffset: number;
}

export interface MapLayerConfig {
  id: string;
  label: string;
}

export interface MapLabelItem {
  text: string;
  position: number[];
  layerId: string;
  rotation?: number;
  size?: number;
}

export interface MapExtractItem {
  name: string;
  faction: string;
  position: number[];
  layerId: string;
}

export interface MapTransitItem {
  description: string;
  position: number[];
  layerId: string;
}

export interface MapPointsData {
  extracts: MapExtractItem[];
  transits: MapTransitItem[];
}

export type MapDataMode = 'regular' | 'pvp-season';

export interface MapPointsCache {
  updatedAt: number;
  source: string;
  gameMode: string;
  points: Record<string, MapPointsData>;
  warnings?: string[];
}

export interface MapPointsCaches {
  regular: MapPointsCache | null;
  pvpSeason: MapPointsCache | null;
}

export interface MapObjectivesCache {
  updatedAt: number;
  source: string;
  objectives: Record<string, MapObjectiveEntry[]>;
  warnings?: string[];
}

export type QuestProgressMode = 'pvp' | 'pve' | 'pvps';

export interface ModeQuestProgress {
  autoCompleted: string[];
  autoAccepted: string[];
  manualCompleted: string[];
  manualUncompleted: string[];
  dismissedInferred: string[];
  seasonId?: string | null;
  lastScannedAt?: number;
}

export interface QuestProgressStore {
  activeMode: QuestProgressMode;
  seasonId: string;
  seasonStartSec: number;
  modes: Record<QuestProgressMode, ModeQuestProgress>;
  lastScannedAt: number;
}

export interface ScanQuestLogsResult {
  store: QuestProgressStore;
  mode: string;
  scannedFiles: number;
  skippedFiles: number;
  parsedEvents: number;
}

export interface SeasonAndPrereqsPayload {
  seasonId: string;
  seasonStartSec: number;
  prereqs: Record<string, string[]>;
  store: QuestProgressStore;
}

export interface InferredQuestItem {
  id: string;
  name: string;
  fromName: string;
}

export interface MapObjectiveLocation {
  id: string;
  title: string;
  floor: string;
  layerId: string;
  position: number[];
  area?: number[][];
  images?: string[];
}

export interface MapObjectiveEntry {
  id: string;
  kind: 'task' | 'story' | 'event';
  name: string;
  trader?: string;
  search?: string;
  objectives?: string[];
  locations: MapObjectiveLocation[];
}

export type TarkovMapConfig = {
  id: string;
  nameZh: string;
  nameEn: string;
  svgPath: string;
  defaultLayer: string;
  layers: MapLayerConfig[];
} & (MapBounds | { affine: MapAffineCalibration });

export interface ScreenshotCoord {
  x: number;
  y: number;
  z: number;
  qx: number;
  qy: number;
  qz: number;
  qw: number;
  filename: string;
  timestamp: number;
}

export interface SvgPosition {
  svgX: number;
  svgY: number;
  headingDeg: number;
}

export interface AppSettings {
  playerName: string;
  lastServerAddr: string;
  lanShareEnabled: boolean;
  lanSharePort: number;
  mapDataProxy: string;
  mapDataGameMode: string;
  screenshotDir: string;
  logsDir: string;
  autoDeleteScreenshot: boolean;
  maxScreenshotsKeep: number;
  autoSwitchMapByLog: boolean;
  autoCenterOnCoord: boolean;
  lastSelectedMapId: string;
}

export interface WatcherStatus {
  screenshotWatching: boolean;
  screenshotError?: string;
  logWatching: boolean;
  logError?: string;
}

export interface DetectedPaths {
  screenshotDir?: string;
  logsDir?: string;
}

export interface MapDetectedPayload {
  mapId: string;
  rawLocation: string;
}

export interface TeamMemberInfo {
  peerId: string;
  playerName: string;
  mapId: string;
  x: number | null;
  y: number | null;
  z: number | null;
  updatedAt: number;
}

export interface TeamRoomState {
  inRoom: boolean;
  isHost: boolean;
  mode: string;
  selfPeerId: string;
  roomCode: string;
  fullCode: string;
  memberCount: number;
  members: TeamMemberInfo[];
}

export interface ServerRoomSummary {
  roomId: string;
  roomName: string;
  hostName: string;
  memberCount: number;
}

export interface ServerConnectionStatus {
  connected: boolean;
  addr: string;
}

export interface LanServerStatus {
  running: boolean;
  url: string;
  error?: string;
}

export interface LanSnapshot {
  mapId: string;
  playerName: string;
  latestCoord: ScreenshotCoord | null;
  teammates: TeamMemberInfo[];
}

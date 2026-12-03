import { invoke } from '@tauri-apps/api/core';

export type Format = 'markdown' | 'text';
export type ExportFormat = 'markdown' | 'text';
export type ProjectExportFormat = ExportFormat | 'folder' | 'backup';
export type Cursor = { start: number; end: number; scrollTop?: number | null; formatted?: {start: number; end: number; scrollTop: number} | null };

export interface Project {
  id: string;
  title: string;
  chapters: string[];
}

export interface SearchHit {
  id: string;
  title: string;
  excerpt: string | null;
  line: number | null;
  cursor: Cursor | null;
}

export interface Snapshot {
  id: string;
  created: number;
  kind: 'manual' | 'automatic' | 'beforeRestore';
  label: string | null;
}

export interface Summary {
  id: string;
  title: string;
  format: Format;
  starred: boolean;
  archived: boolean;
  modified: number;
  projectId: string | null;
}

export interface Draft {
  summary: Summary;
  text: string;
  cursor: Cursor;
}

export interface Preferences {
  theme: 'system' | 'light' | 'paper' | 'dark';
  font: 'serif' | 'sans' | 'mono';
  fontSize: number;
  titleFontSize: number;
  lineHeight: number;
  editorWidth: number;
  typingGuide: number;
  showTitle: boolean;
  showStatusBar: boolean;
  spellcheck: boolean;
  timerMinutes: number;
  wordGoal: number;
  sidebar: boolean;
  focus: boolean;
  typewriter: boolean;
  typewriterUpper: boolean;
  focusLines: number;
  paragraphFocus: boolean;
  contextMode: 'show' | 'dim' | 'hide';
  formattedMarkdown: boolean;
}

export type WritingView = Pick<Preferences, 'typewriter' | 'typewriterUpper' | 'focusLines' | 'paragraphFocus' | 'contextMode'>;

export const defaultPreferences: Preferences = {
  theme: 'system', font: 'serif', fontSize: 21, titleFontSize: 52, lineHeight: 1.75, editorWidth: 690,
  typingGuide: 0, showTitle: true, showStatusBar: true, spellcheck: true, timerMinutes: 25, wordGoal: 500,
  sidebar: true, focus: false, typewriter: false,
  typewriterUpper: false, focusLines: 0, paragraphFocus: false, contextMode: 'hide', formattedMarkdown: false,
};

interface Workspace {
  documents: Summary[];
  active: Draft | null;
  preferences: Preferences;
  recent: string[];
  projects: Project[];
}

export const desktop = {
  workspace: () => invoke<Workspace>('workspace'),
  open: (id: string) => invoke<Draft>('open_document', { id }),
  create: (format: Format, projectId: string | null = null) => invoke<Draft>('new_document', { format, projectId }),
  duplicate: (id: string) => invoke<Draft>('duplicate_document', { id }),
  save: (id: string, text: string | null, cursor: Cursor) =>
    invoke<number>('save_document', { id, text, cursor }),
  rename: (id: string, title: string) => invoke<Summary>('rename_document', { id, title }),
  star: (id: string, starred: boolean) => invoke<Summary>('star_document', { id, starred }),
  archive: (id: string, archived: boolean) => invoke<Summary>('archive_document', { id, archived }),
  savePreferences: (preferences: Preferences) => invoke<void>('save_preferences', { preferences }),
  import: (projectId: string | null = null) => invoke<Draft | null>('import_document', { projectId }),
  export: (id: string, format: ExportFormat) => invoke<boolean>('export_document', { id, format }),
  projects: () => invoke<Project[]>('list_projects'),
  createProject: (title: string) => invoke<Project>('create_project', { title }),
  renameProject: (id: string, title: string) => invoke<Project>('rename_project', { id, title }),
  moveChapter: (id: string, projectId: string | null) => invoke<Summary>('move_chapter', { id, projectId }),
  reorderChapter: (projectId: string, id: string, step: number) => invoke<Project>('reorder_chapter', { projectId, id, step }),
  exportProject: (id: string, format: ProjectExportFormat) => invoke<string | null>('export_project', { id, format }),
  importProject: () => invoke<Project | null>('import_project'),
  search: (query: string, projectId: string | null) => invoke<SearchHit[]>('search_manuscript', { query, projectId }),
  snapshots: (id: string) => invoke<Snapshot[]>('list_snapshots', { id }),
  readSnapshot: (id: string, snapshotId: string) => invoke<string>('read_snapshot', { id, snapshotId }),
  makeSnapshot: (id: string, label: string | null) => invoke<Snapshot>('make_snapshot', { id, label }),
  restoreSnapshot: (id: string, snapshotId: string) => invoke<Draft>('restore_snapshot', { id, snapshotId }),
};

export const formatName = (format: Format) => format === 'markdown' ? 'Markdown' : 'Plain text';
export const message = (error: unknown) => error instanceof Error ? error.message : String(error);

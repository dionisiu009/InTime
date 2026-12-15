import type { ObjectType } from '$lib/domain/types';
import {
  Activity,
  AlarmClock,
  Archive,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  ArrowUpRight,
  Banknote,
  Bell,
  BookOpen,
  Bookmark,
  Briefcase,
  Calendar,
  CalendarHeart,
  Check,
  CheckSquare,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronUp,
  CircleDot,
  Clock,
  Code2,
  Coffee,
  Copy,
  CornerDownRight,
  CornerUpLeft,
  Cpu,
  CreditCard,
  Delete,
  DollarSign,
  Dumbbell,
  Edit3,
  Eye,
  EyeOff,
  File,
  FileText,
  Flame,
  Flower2,
  Folder,
  FolderPlus,
  Globe,
  GraduationCap,
  HandCoins,
  Hash,
  Heart,
  Home,
  Image,
  Inbox,
  KeyRound,
  Landmark,
  Laptop,
  Layers,
  Link2,
  ListChecks,
  Lock,
  Maximize2,
  Menu,
  MessageSquare,
  MessageSquareDot,
  Mic,
  Minus,
  Moon,
  MoreHorizontal,
  MoreVertical,
  Music,
  Network,
  Palette,
  PanelLeftClose,
  PanelLeftOpen,
  Paperclip,
  Pause,
  Pencil,
  Pin,
  Plane,
  Play,
  Plus,
  RefreshCw,
  Repeat,
  RotateCcw,
  RotateCw,
  Rss,
  Scale,
  Scissors,
  Search,
  Server,
  Settings,
  Share2,
  Shield,
  ShoppingCart,
  SlidersHorizontal,
  Sparkles,
  Star,
  StickyNote,
  Tag,
  Target,
  Timer,
  Trash2,
  TrendingUp,
  Upload,
  User,
  Users,
  Wallet,
  Waypoints,
  X,
  Zap,
} from 'lucide-svelte';

export type IconComponent = typeof Zap;

export interface IconEntry {
  name: string;
  category: 'work' | 'finance' | 'objects' | 'lifestyle' | 'tech';
  tags: string[];
  component: IconComponent;
}

export const ICON_CATALOG: IconEntry[] = [
  { name: 'zap', category: 'work', tags: ['energy', 'fast', 'mvp', 'bolt'], component: Zap },
  { name: 'circle-dot', category: 'work', tags: ['focus', 'active', 'target'], component: CircleDot },
  { name: 'check-square', category: 'objects', tags: ['task', 'todo', 'done'], component: CheckSquare },
  { name: 'file-text', category: 'objects', tags: ['note', 'doc', 'markdown'], component: FileText },
  { name: 'flame', category: 'lifestyle', tags: ['habit', 'streak', 'fire'], component: Flame },
  { name: 'user', category: 'objects', tags: ['person', 'contact', 'profile'], component: User },
  { name: 'users', category: 'objects', tags: ['meeting', 'team', 'call'], component: Users },
  { name: 'banknote', category: 'finance', tags: ['money', 'cash', 'income', 'salary'], component: Banknote },
  { name: 'wallet', category: 'finance', tags: ['money', 'budget', 'account'], component: Wallet },
  { name: 'credit-card', category: 'finance', tags: ['card', 'bank', 'payment'], component: CreditCard },
  { name: 'hand-coins', category: 'finance', tags: ['debt', 'borrow', 'lend'], component: HandCoins },
  { name: 'shopping-cart', category: 'finance', tags: ['groceries', 'shop', 'expense'], component: ShoppingCart },
  { name: 'dollar-sign', category: 'finance', tags: ['currency', 'price', 'transaction'], component: DollarSign },
  { name: 'trending-up', category: 'finance', tags: ['growth', 'goal', 'invest'], component: TrendingUp },
  { name: 'file', category: 'objects', tags: ['attachment', 'pdf', 'document'], component: File },
  { name: 'image', category: 'objects', tags: ['photo', 'picture', 'media'], component: Image },
  { name: 'mic', category: 'objects', tags: ['voice', 'audio', 'record'], component: Mic },
  { name: 'link-2', category: 'objects', tags: ['url', 'web', 'bookmark'], component: Link2 },
  { name: 'calendar', category: 'objects', tags: ['date', 'schedule', 'day'], component: Calendar },
  { name: 'calendar-heart', category: 'objects', tags: ['significant', 'anniversary', 'event'], component: CalendarHeart },
  { name: 'book-open', category: 'objects', tags: ['book', 'read', 'study'], component: BookOpen },
  { name: 'lock', category: 'tech', tags: ['secret', 'password', 'ssh', 'security'], component: Lock },
  { name: 'key-round', category: 'tech', tags: ['secret', 'key', 'auth'], component: KeyRound },
  { name: 'shield', category: 'tech', tags: ['security', 'privacy'], component: Shield },
  { name: 'code-2', category: 'tech', tags: ['rust', 'dev', 'programming'], component: Code2 },
  { name: 'cpu', category: 'tech', tags: ['system', 'hardware', 'tech'], component: Cpu },
  { name: 'server', category: 'tech', tags: ['homelab', 'iroh', 'cloud'], component: Server },
  { name: 'laptop', category: 'tech', tags: ['work', 'freelance', 'computer'], component: Laptop },
  { name: 'globe', category: 'work', tags: ['space', 'web', 'network'], component: Globe },
  { name: 'briefcase', category: 'work', tags: ['work', 'job', 'office'], component: Briefcase },
  { name: 'folder', category: 'work', tags: ['project', 'group'], component: Folder },
  { name: 'layers', category: 'work', tags: ['design', 'ui', 'stack'], component: Layers },
  { name: 'palette', category: 'work', tags: ['design', 'color', 'art'], component: Palette },
  { name: 'graduation-cap', category: 'work', tags: ['study', 'university', 'diploma'], component: GraduationCap },
  { name: 'target', category: 'work', tags: ['goal', 'aim'], component: Target },
  { name: 'timer', category: 'work', tags: ['pomodoro', 'focus', 'clock'], component: Timer },
  { name: 'clock', category: 'work', tags: ['time', 'deadline'], component: Clock },
  { name: 'flower-2', category: 'lifestyle', tags: ['lotus', 'rest', 'mindful', 'recovery'], component: Flower2 },
  { name: 'heart', category: 'lifestyle', tags: ['health', 'love', 'care'], component: Heart },
  { name: 'coffee', category: 'lifestyle', tags: ['cafe', 'break', 'dining'], component: Coffee },
  { name: 'dumbbell', category: 'lifestyle', tags: ['sport', 'gym', 'workout'], component: Dumbbell },
  { name: 'activity', category: 'lifestyle', tags: ['energy', 'pulse', 'sport'], component: Activity },
  { name: 'sparkles', category: 'lifestyle', tags: ['life', 'growth', 'magic'], component: Sparkles },
  { name: 'music', category: 'lifestyle', tags: ['audio', 'song'], component: Music },
  { name: 'plane', category: 'lifestyle', tags: ['travel', 'trip'], component: Plane },
  { name: 'home', category: 'lifestyle', tags: ['house', 'family'], component: Home },
  { name: 'star', category: 'work', tags: ['favorite', 'important'], component: Star },
  { name: 'bookmark', category: 'work', tags: ['save', 'collection'], component: Bookmark },
  { name: 'tag', category: 'work', tags: ['label', 'category'], component: Tag },
  { name: 'hash', category: 'work', tags: ['tag', 'channel'], component: Hash },
  { name: 'rss', category: 'tech', tags: ['feed', 'news'], component: Rss },
  { name: 'waypoints', category: 'work', tags: ['graph', 'nodes', 'links', 'network'], component: Waypoints },
  { name: 'network', category: 'tech', tags: ['graph', 'nodes', 'mesh'], component: Network },
  { name: 'share-2', category: 'work', tags: ['graph', 'connections', 'links'], component: Share2 },
];

const ICON_MAP = new Map<string, IconComponent>(
  ICON_CATALOG.map((entry) => [entry.name, entry.component]),
);

// Also register UI utility icons
ICON_MAP.set('arrow-up-right', ArrowUpRight);
ICON_MAP.set('inbox', Inbox);
ICON_MAP.set('archive', Archive);
ICON_MAP.set('trash-2', Trash2);
ICON_MAP.set('search', Search);
ICON_MAP.set('message-square-dot', MessageSquareDot);
ICON_MAP.set('sticky-note', StickyNote);
ICON_MAP.set('paperclip', Paperclip);
ICON_MAP.set('scale', Scale);
ICON_MAP.set('delete', Delete);
ICON_MAP.set('landmark', Landmark);

export const EMOJI_CATALOG: { emoji: string; keywords: string }[] = [
  { emoji: '⚡', keywords: 'energy bolt zap fast' },
  { emoji: '🪷', keywords: 'lotus calm recovery mindfulness' },
  { emoji: '🔥', keywords: 'fire streak habit hot' },
  { emoji: '🎯', keywords: 'target goal focus' },
  { emoji: '🦀', keywords: 'rust crab code' },
  { emoji: '💰', keywords: 'money budget income cash' },
  { emoji: '💳', keywords: 'card bank payment' },
  { emoji: '📚', keywords: 'books study read' },
  { emoji: '🔐', keywords: 'lock secret security' },
  { emoji: '🎨', keywords: 'art palette design' },
  { emoji: '🚀', keywords: 'launch mvp rocket' },
  { emoji: '🧠', keywords: 'brain think deep' },
  { emoji: '☕', keywords: 'coffee break cafe' },
  { emoji: '🏃', keywords: 'run sport health' },
  { emoji: '🎧', keywords: 'audio voice music' },
  { emoji: '🌐', keywords: 'globe web space' },
  { emoji: '📅', keywords: 'calendar date event' },
  { emoji: '✨', keywords: 'sparkles growth' },
];

export const ACCENT_SWATCHES = [
  '#FF7A00',
  '#4B8BFF',
  '#6BD968',
  '#A78BFA',
  '#F5B731',
  '#38BDF8',
  '#EF4444',
  '#EC4899',
];

export function isEmojiIcon(icon: string | null | undefined): boolean {
  if (!icon) return false;
  return !/^[a-z0-9-]+$/.test(icon);
}

export function resolveIconComponent(name: string | null | undefined, fallback: IconComponent = CircleDot): IconComponent {
  if (!name) return fallback;
  return ICON_MAP.get(name) ?? fallback;
}

export function getDefaultTypeIcon(type: ObjectType): IconComponent {
  switch (type) {
    case 'task':
      return CheckSquare;
    case 'note':
      return FileText;
    case 'habit':
      return Flame;
    case 'person':
      return User;
    case 'transaction':
      return Banknote;
    case 'file':
      return File;
    case 'meeting':
      return Users;
    case 'voice_note':
      return Mic;
    case 'link':
      return Link2;
    case 'significant_date':
      return CalendarHeart;
    case 'book':
      return BookOpen;
    case 'secret':
      return Lock;
  }
}

export function getDefaultTypeColor(type: ObjectType): string {
  switch (type) {
    case 'task':
      return '#FF7A00';
    case 'note':
      return '#4B8BFF';
    case 'habit':
      return '#6BD968';
    case 'person':
      return '#A78BFA';
    case 'transaction':
      return '#F5B731';
    case 'file':
      return '#38BDF8';
    case 'meeting':
      return '#38BDF8';
    case 'voice_note':
      return '#FF7A00';
    case 'link':
      return '#4B8BFF';
    case 'significant_date':
      return '#F5B731';
    case 'book':
      return '#6BD968';
    case 'secret':
      return '#A78BFA';
  }
}

export const UI_ICONS = {
  Activity,
  AlarmClock,
  Archive,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  ArrowUpRight,
  Bell,
  Calendar,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronUp,
  CircleDot,
  Clock,
  Copy,
  CornerDownRight,
  CornerUpLeft,
  Delete,
  Edit3,
  Eye,
  EyeOff,
  Flame,
  Flower2,
  FolderPlus,
  Globe,
  Inbox,
  Landmark,
  Layers,
  Link2,
  ListChecks,
  Lock,
  Maximize2,
  Menu,
  MessageSquare,
  MessageSquareDot,
  Minus,
  Moon,
  MoreHorizontal,
  MoreVertical,
  Network,
  PanelLeftClose,
  PanelLeftOpen,
  Paperclip,
  Pause,
  Pencil,
  Pin,
  Play,
  Plus,
  RefreshCw,
  Repeat,
  RotateCcw,
  RotateCw,
  Scale,
  Scissors,
  Search,
  Settings,
  Share2,
  SlidersHorizontal,
  StickyNote,
  Tag,
  Timer,
  Trash2,
  Upload,
  User,
  Wallet,
  Waypoints,
  X,
  Zap,
};

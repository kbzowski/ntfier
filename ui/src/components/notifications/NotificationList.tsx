import { useVirtualizer } from "@tanstack/react-virtual";
import {
	CheckCheck,
	Eye,
	EyeOff,
	Hash,
	Inbox,
	Search,
	Star,
	X,
} from "lucide-react";
import {
	memo,
	type ReactNode,
	useCallback,
	useDeferredValue,
	useEffect,
	useMemo,
	useRef,
	useState,
} from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
	Tooltip,
	TooltipContent,
	TooltipProvider,
	TooltipTrigger,
} from "@/components/ui/tooltip";
import { useTauriEvent } from "@/hooks/useTauriEvent";
import { isAlwaysCollapsed } from "@/lib/constants";
import { matchesSearch } from "@/lib/notificationSearch";
import { notificationsApi } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import { events } from "@/types/bindings";
import type {
	MessageLayout,
	Notification as NotificationType,
	Subscription,
} from "@/types/ntfy";
import { EmptyState } from "./EmptyState";
import { NotificationCard } from "./NotificationCard";
import { DayHeading, isSameDay } from "./RelativeTime";

interface NotificationListHeaderProps {
	icon: ReactNode;
	title: string;
	unreadCount: number;
	onMarkAllAsRead: () => void;
	showIgnored: boolean;
	onShowIgnoredChange: (show: boolean) => void;
	hasIgnored: boolean;
	onSearchClick: () => void;
}

const NotificationListHeader = memo(function NotificationListHeader({
	icon,
	title,
	unreadCount,
	onMarkAllAsRead,
	showIgnored,
	onShowIgnoredChange,
	hasIgnored,
	onSearchClick,
}: NotificationListHeaderProps) {
	return (
		<div className="flex items-center justify-between px-6 py-4 border-b border-border">
			<div className="flex items-center gap-2">
				{icon}
				<h1 className="text-lg font-semibold">{title}</h1>
				{unreadCount > 0 ? (
					<span className="text-sm text-muted-foreground">
						({unreadCount} unread)
					</span>
				) : null}
			</div>
			<div className="flex items-center gap-2">
				{hasIgnored ? (
					<Button
						variant="ghost"
						size="sm"
						onClick={() => onShowIgnoredChange(!showIgnored)}
					>
						{showIgnored ? (
							<EyeOff className="h-4 w-4" />
						) : (
							<Eye className="h-4 w-4" />
						)}
						{showIgnored ? "Hide ignored" : "Show ignored"}
					</Button>
				) : null}
				{unreadCount > 0 ? (
					<TooltipProvider>
						<Tooltip>
							<TooltipTrigger asChild>
								<Button
									variant="ghost"
									size="sm"
									className="gap-2"
									onClick={onMarkAllAsRead}
								>
									<CheckCheck className="h-4 w-4" />
									Mark all read
								</Button>
							</TooltipTrigger>
							<TooltipContent>
								<p>Mark all notifications as read</p>
							</TooltipContent>
						</Tooltip>
					</TooltipProvider>
				) : null}
				<Button
					variant="ghost"
					size="icon"
					className="h-8 w-8"
					aria-label="Search notifications"
					title="Search (Ctrl+F)"
					onClick={onSearchClick}
				>
					<Search className="h-4 w-4" />
				</Button>
			</div>
		</div>
	);
});

function getHeaderIcon(
	isFavoritesView: boolean,
	isAllView: boolean,
): ReactNode {
	if (isFavoritesView) return <Star className="h-5 w-5 text-yellow-500" />;
	if (isAllView) return <Inbox className="h-5 w-5 text-muted-foreground" />;
	return <Hash className="h-5 w-5 text-muted-foreground" />;
}

/** First guess at a row's height, until it is measured. */
const ESTIMATED_HEIGHT: Record<MessageLayout, number> = {
	cards: 120,
	tickets: 130,
	notes: 100,
	logbook: 90,
	inbox: 40,
	chat: 70,
};

/** Layouts that need space around and between the messages. */
const BOXED_LAYOUTS: ReadonlySet<MessageLayout> = new Set([
	"cards",
	"tickets",
	"notes",
]);

const EMPTY_SUBSCRIPTIONS: Subscription[] = [];

interface NotificationListProps {
	subscription: Subscription | null;
	subscriptions?: Subscription[];
	notifications: NotificationType[];
	onMarkAsRead: (id: string) => void;
	onMarkAllAsRead: () => void;
	onDelete: (id: string) => void;
	onToggleFavorite?: (id: string) => void;
	onExpandedChange?: (id: string, expanded: boolean) => void;
	layout: MessageLayout;
	compactView?: boolean;
	isFavoritesView?: boolean;
}

export const NotificationList = memo(function NotificationList({
	subscription,
	subscriptions = EMPTY_SUBSCRIPTIONS,
	notifications,
	onMarkAsRead,
	onMarkAllAsRead,
	onDelete,
	onToggleFavorite,
	onExpandedChange,
	layout,
	compactView = false,
	isFavoritesView = false,
}: NotificationListProps) {
	const isCollapsible = compactView || isAlwaysCollapsed(layout);
	const isAllView = !subscription && !isFavoritesView;
	const scrollContainerRef = useRef<HTMLDivElement>(null);
	const [deletingIds, setDeletingIds] = useState<Set<string>>(new Set());
	const [showIgnored, setShowIgnored] = useState(false);
	const searchInputRef = useRef<HTMLInputElement>(null);
	const [searchOpen, setSearchOpen] = useState(false);
	const [searchText, setSearchText] = useState("");
	// Filtering a long list must not hold up typing
	const query = useDeferredValue(searchText.trim());

	const openSearch = useCallback(() => {
		setSearchOpen(true);
		// Already open: the field's autoFocus won't run again
		searchInputRef.current?.select();
	}, []);

	const changeSearch = (text: string) => {
		setSearchText(text);
		scrollContainerRef.current?.scrollTo({ top: 0 });
	};

	const closeSearch = () => {
		setSearchOpen(false);
		changeSearch("");
	};

	const isWelcome =
		!subscription && !isFavoritesView && subscriptions.length === 0;

	useEffect(() => {
		if (isWelcome) return;
		const onKeyDown = (e: KeyboardEvent) => {
			if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey) return;
			if (e.key.toLowerCase() !== "f") return;
			// Replaces the webview's own find, which only sees the rows on screen
			e.preventDefault();
			// An open dialog or drawer keeps the focus
			if (document.querySelector('[role="dialog"], [role="alertdialog"]'))
				return;
			openSearch();
		};
		window.addEventListener("keydown", onKeyDown);
		return () => window.removeEventListener("keydown", onKeyDown);
	}, [isWelcome, openSearch]);

	// Scroll to top when window is shown (tray icon click)
	useTauriEvent(events.windowShown, () => {
		scrollContainerRef.current?.scrollTo({ top: 0 });
	});

	const handleDelete = useCallback(
		(id: string) => {
			setDeletingIds((prev) => new Set(prev).add(id));
			// Wait for animation to finish, then actually delete
			setTimeout(() => {
				setDeletingIds((prev) => {
					const next = new Set(prev);
					next.delete(id);
					return next;
				});
				onDelete(id);
			}, 300);
		},
		[onDelete],
	);

	const handleExpandedChange = useCallback(
		(notificationId: string, expanded: boolean) => {
			// Persist expanded state to database
			notificationsApi.setExpanded(notificationId, expanded).catch((err) => {
				console.error("[Background] Failed to persist expand state:", err);
			});
			// Notify parent to update local state
			if (onExpandedChange) {
				onExpandedChange(notificationId, expanded);
			}
		},
		[onExpandedChange],
	);

	// Create lookup map for topic names
	const topicNames = useMemo(() => {
		const map = new Map<string, string>();
		for (const sub of subscriptions) {
			map.set(sub.id, sub.displayName || sub.topic);
		}
		return map;
	}, [subscriptions]);

	const unreadCount = useMemo(() => {
		let count = 0;
		for (const n of notifications) {
			if (!n.read && !n.ignored) count++;
		}
		return count;
	}, [notifications]);

	const hasIgnored = useMemo(
		() => notifications.some((n) => n.ignored),
		[notifications],
	);

	const visibleNotifications = useMemo(
		() =>
			notifications.filter(
				(n) => (showIgnored || !n.ignored) && matchesSearch(n, query),
			),
		[notifications, showIgnored, query],
	);

	const virtualizer = useVirtualizer({
		count: visibleNotifications.length,
		getScrollElement: () => scrollContainerRef.current,
		estimateSize: () => ESTIMATED_HEIGHT[layout],
		overscan: 5,
		getItemKey: (i) => visibleNotifications[i].id,
	});

	if (isWelcome) {
		return <EmptyState type="no-topic" />;
	}

	const showTopicName = isAllView || isFavoritesView;
	const headerTitle = isFavoritesView
		? "Favorites"
		: subscription
			? subscription.displayName || subscription.topic
			: "All Notifications";

	return (
		<div className="flex-1 flex flex-col min-h-0 overflow-hidden">
			<NotificationListHeader
				icon={getHeaderIcon(isFavoritesView, isAllView)}
				title={headerTitle}
				// "Mark all read" would also hit messages the search hides
				unreadCount={query ? 0 : unreadCount}
				onMarkAllAsRead={onMarkAllAsRead}
				showIgnored={showIgnored}
				onShowIgnoredChange={setShowIgnored}
				hasIgnored={hasIgnored}
				onSearchClick={openSearch}
			/>

			{searchOpen ? (
				// Floats over the list's corner, like a browser's find box
				<div className="relative z-10">
					<search className="absolute right-4 top-2 flex w-80 max-w-[calc(100%-2rem)] items-center gap-1 rounded-md border border-border bg-popover p-1 text-popover-foreground shadow-lg">
						<Input
							ref={searchInputRef}
							autoFocus
							className="h-8 border-0 bg-transparent shadow-none focus-visible:ring-0 dark:bg-transparent"
							aria-label="Search notifications"
							placeholder="Search…"
							value={searchText}
							onChange={(e) => changeSearch(e.target.value)}
							onKeyDown={(e) => {
								if (e.key === "Escape") closeSearch();
							}}
						/>
						<span
							role="status"
							className="shrink-0 text-xs text-muted-foreground"
						>
							{query ? `${visibleNotifications.length} found` : null}
						</span>
						<Button
							variant="ghost"
							size="icon"
							className="h-7 w-7 shrink-0"
							aria-label="Close search"
							onClick={closeSearch}
						>
							<X className="h-4 w-4" />
						</Button>
					</search>
				</div>
			) : null}

			{visibleNotifications.length === 0 ? (
				<EmptyState type={query ? "no-results" : "no-notifications"} />
			) : (
				<div
					ref={scrollContainerRef}
					className="flex-1 overflow-y-auto min-h-0"
				>
					<div
						className={cn(
							BOXED_LAYOUTS.has(layout) ? "p-3" : "pb-3",
							layout === "chat" && "pt-1.5",
							// Keeps the search box off the first message
							searchOpen && "pt-14",
						)}
					>
						<div
							className="relative"
							style={{ height: virtualizer.getTotalSize() }}
						>
							{virtualizer.getVirtualItems().map((item) => {
								const notification = visibleNotifications[item.index];
								const previous = visibleNotifications[item.index - 1];
								return (
									<div
										key={item.key}
										data-index={item.index}
										ref={virtualizer.measureElement}
										className={cn(
											"absolute top-0 left-0 w-full",
											BOXED_LAYOUTS.has(layout) && "pb-1.5",
										)}
										style={{ transform: `translateY(${item.start}px)` }}
									>
										{layout === "logbook" &&
										(!previous ||
											!isSameDay(
												previous.timestamp,
												notification.timestamp,
											)) ? (
											<DayHeading timestamp={notification.timestamp} />
										) : null}
										{/* delete keyframes animate transform, so they can't share the positioned wrapper */}
										<div
											className={cn(
												deletingIds.has(notification.id) &&
													"notification-deleting",
												notification.ignored && "opacity-50",
											)}
										>
											<NotificationCard
												notification={notification}
												layout={layout}
												continuesTopic={
													previous?.topicId === notification.topicId
												}
												topicName={
													showTopicName
														? topicNames.get(notification.topicId)
														: undefined
												}
												onMarkAsRead={onMarkAsRead}
												onDelete={handleDelete}
												onToggleFavorite={onToggleFavorite}
												isCollapsible={isCollapsible}
												isExpanded={!isCollapsible || notification.isExpanded}
												onExpandedChange={handleExpandedChange}
											/>
										</div>
									</div>
								);
							})}
						</div>
					</div>
				</div>
			)}
		</div>
	);
});

import type { Notification } from "@/types/ntfy";

type SearchableFields = Pick<
	Notification,
	"title" | "message" | "tags" | "emojiTags"
>;

/** Whether the title, message or a tag contains the query, ignoring case. */
export function matchesSearch(n: SearchableFields, query: string): boolean {
	if (!query) return true;
	const needle = query.toLowerCase();
	return [n.title, n.message, ...n.tags, ...n.emojiTags].some((text) =>
		text.toLowerCase().includes(needle),
	);
}

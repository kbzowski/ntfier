import type { HttpHeader } from "@/types/ntfy";

/** Trims the typed headers and drops rows left empty. */
export function cleanHeaders(rows: HttpHeader[]): HttpHeader[] {
	return rows
		.map((h) => ({ name: h.name.trim(), value: h.value.trim() }))
		.filter((h) => h.name || h.value);
}

/** Whether every row that isn't empty has both a name and a value. */
export function headersComplete(rows: HttpHeader[]): boolean {
	return cleanHeaders(rows).every((h) => h.name && h.value);
}

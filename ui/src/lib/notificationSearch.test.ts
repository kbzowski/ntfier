import { describe, expect, it } from "vitest";
import { matchesSearch } from "./notificationSearch";

const n = {
	title: "Disk Space",
	message: "nas-01 is 91% full",
	tags: ["backup"],
	emojiTags: ["warning"],
};

describe("matchesSearch", () => {
	it("matches title, message, tags and emoji tags, ignoring case", () => {
		for (const query of ["disk", "NAS-01", "Back", "warning"]) {
			expect(matchesSearch(n, query), query).toBe(true);
		}
		expect(matchesSearch(n, "printer")).toBe(false);
	});

	it("takes % and _ literally", () => {
		expect(matchesSearch(n, "91%")).toBe(true);
		expect(matchesSearch(n, "nas_01")).toBe(false);
	});

	it("matches everything without a query", () => {
		expect(matchesSearch(n, "")).toBe(true);
	});
});

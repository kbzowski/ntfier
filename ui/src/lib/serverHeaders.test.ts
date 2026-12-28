import { describe, expect, it } from "vitest";
import { cleanHeaders, headersComplete } from "./serverHeaders";

describe("server headers", () => {
	it("trims rows and drops empty ones", () => {
		expect(
			cleanHeaders([
				{ name: " X-A ", value: " 1 " },
				{ name: " ", value: "" },
			]),
		).toEqual([{ name: "X-A", value: "1" }]);
	});

	it("is complete unless a row has only a name or only a value", () => {
		expect(headersComplete([])).toBe(true);
		expect(headersComplete([{ name: "", value: "" }])).toBe(true);
		expect(headersComplete([{ name: "X-A", value: " " }])).toBe(false);
		expect(headersComplete([{ name: "", value: "1" }])).toBe(false);
	});
});

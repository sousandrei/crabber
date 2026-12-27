import { afterEach, expect, it, rs } from "@rstest/core";
import { cleanup, fireEvent, render } from "@testing-library/react";
import { SearchInput } from "./SearchInput";

afterEach(() => {
  cleanup();
  rs.useRealTimers();
});

it("cancels the delayed search when Enter submits or Escape clears", () => {
  rs.useFakeTimers();
  const search = rs.fn();
  const view = render(<SearchInput label="Search" placeholder="Title" onSearch={search} />);
  const field = view.getByRole("searchbox");
  fireEvent.change(field, { target: { value: "Dun" } });
  fireEvent.change(field, { target: { value: "Dune" } });
  expect(search).not.toHaveBeenCalled();
  fireEvent.keyDown(field, { key: "Enter" });
  expect(search.mock.calls).toEqual([["Dune"]]);
  rs.runOnlyPendingTimers();
  fireEvent.change(field, { target: { value: "Dune 2" } });
  fireEvent.keyDown(field, { key: "Escape" });
  rs.runOnlyPendingTimers();
  expect(search.mock.calls).toEqual([["Dune"], [""]]);
});

it("keeps a word boundary when a debounced query returns from the URL", () => {
  rs.useFakeTimers();
  const search = rs.fn();
  const props = { label: "Search", placeholder: "Title", onSearch: search };
  const view = render(<SearchInput {...props} scope="/" />);
  const field = view.getByRole("searchbox");
  fireEvent.change(field, { target: { value: "Star " } });
  rs.advanceTimersByTime(300);
  view.rerender(<SearchInput {...props} scope="/search" initialQuery="Star" />);
  expect(view.getByDisplayValue(/^Star $/, { trim: false })).toBe(field);
  fireEvent.change(field, { target: { value: "Star Wars" } });
  rs.advanceTimersByTime(300);
  expect(search.mock.calls).toEqual([["Star"], ["Star Wars"]]);
});

it("cancels a pending search when navigating between pages with no query", () => {
  rs.useFakeTimers();
  const search = rs.fn();
  const props = { label: "Search", placeholder: "Title", onSearch: search };
  const view = render(<SearchInput {...props} scope="/" />);
  fireEvent.change(view.getByRole("searchbox"), { target: { value: "Dune" } });
  view.rerender(<SearchInput {...props} scope="/media" />);
  rs.runOnlyPendingTimers();
  expect(search).not.toHaveBeenCalled();
});

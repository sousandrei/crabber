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

import { afterEach, expect, it, rs } from "@rstest/core";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ConnectionEditor } from "./ConnectionEditor";

afterEach(cleanup);

it("preserves failed input and requires another test when a verified field changes", async () => {
  const user = userEvent.setup();
  const apply = rs.fn(() => undefined);
  const test = rs.fn(async (data: FormData) =>
    data.get("id") === "broken" ? "Site unavailable" : undefined,
  );
  render(
    <ConnectionEditor
      name="Add indexer"
      button="Add indexer"
      disabled={false}
      test={test}
      apply={apply}
    >
      <input aria-label="Site" name="id" required />
    </ConnectionEditor>,
  );

  const click = async (name: string) => user.click(await screen.findByRole("button", { name }));
  await click("Add indexer");
  const field = await screen.findByLabelText("Site");
  await user.type(field, "broken");
  await click("Test connection");
  expect((await screen.findByRole("alert")).textContent).toBe("Site unavailable");
  expect(screen.getByDisplayValue("broken")).toBe(field);
  expect(apply).not.toHaveBeenCalled();

  await user.clear(field);
  await user.type(field, "valid");
  await click("Test connection");
  await screen.findByRole("button", { name: "Apply" });
  await user.type(field, "2");
  await click("Test connection");
  expect(test).toHaveBeenCalledTimes(3);
  await click("Apply");
  expect(apply).toHaveBeenCalledTimes(1);
});

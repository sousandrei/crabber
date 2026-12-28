import { Code, ConnectError } from "@connectrpc/connect";
import { afterEach, expect, it, rs } from "@rstest/core";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ConnectionEditor } from "./ConnectionEditor";
import { useSaveSettings } from "./SaveSettings";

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
  await screen.findByRole("button", { name: "Save" });
  await user.type(field, "2");
  await click("Test connection");
  expect(test).toHaveBeenCalledTimes(3);
  await click("Save");
  expect(apply).toHaveBeenCalledTimes(1);
});

const setup = rs.hoisted(() => ({ completeSetup: rs.fn(), getSettings: rs.fn() }));
rs.mock("../../api/context", () => ({ useSession: () => ({ api: { setup } }) }));

function Editor() {
  const { saving, save } = useSaveSettings();
  return (
    <ConnectionEditor
      name="Add indexer"
      button="Add indexer"
      disabled={saving}
      test={async () => undefined}
      apply={(data) => save({ sources: [{ id: String(data.get("id")) }] })}
    >
      <input aria-label="Site" name="id" required />
    </ConnectionEditor>
  );
}

it("retains a rejected edit and retries only reads while reconnecting after Save", async () => {
  const user = userEvent.setup();
  const cache = new QueryClient();
  setup.completeSetup
    .mockRejectedValueOnce(new ConnectError("Check credentials", Code.InvalidArgument))
    .mockResolvedValueOnce({ reloading: true });
  const fresh = { sourceKinds: { example: "cardigann" } };
  setup.getSettings.mockRejectedValueOnce(new Error("restarting")).mockResolvedValueOnce(fresh);
  render(
    <QueryClientProvider client={cache}>
      <Editor />
    </QueryClientProvider>,
  );
  const click = async (name: string) => user.click(await screen.findByRole("button", { name }));
  await click("Add indexer");
  await user.type(await screen.findByLabelText("Site"), "example");
  await click("Test connection");
  expect(setup.completeSetup).not.toHaveBeenCalled();
  await click("Save");
  expect((await screen.findByRole("alert")).textContent).toBe("Check credentials");
  expect(screen.getByDisplayValue("example")).toBeTruthy();
  await click("Save");
  await waitFor(() => expect(cache.getQueryData(["settings"])).toEqual(fresh), { timeout: 3500 });
  expect(setup.completeSetup).toHaveBeenCalledTimes(2);
  expect(setup.getSettings).toHaveBeenCalledTimes(2);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
});

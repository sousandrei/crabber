import { afterEach, expect, it, rs } from "@rstest/core";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { IndexerFields, indexerChange } from "./IndexerFields";

rs.mock("../../api/context", () => ({
  useSession: () => ({
    api: {
      setup: { listIndexers: async () => ({ definitions: [{ id: "sample", name: "Sample" }] }) },
    },
  }),
}));
afterEach(cleanup);

it("drops the previous indexer ID and credentials when changing to a community definition", async () => {
  const user = userEvent.setup();
  const view = render(
    <QueryClientProvider client={new QueryClient()}>
      <form>
        <IndexerFields />
      </form>
    </QueryClientProvider>,
  );
  await user.type(screen.getByLabelText("API key"), "previousKey");

  async function select(name: string, choice: string) {
    await user.click(screen.getByRole("combobox", { name }));
    await user.click(await screen.findByRole("option", { name: choice }));
  }
  await select("Type", "Community (Cardigann)");
  await select("Community indexer", "Sample");

  const data = new FormData(view.container.querySelector("form") ?? undefined);
  expect(data.getAll("id")).toEqual(["sample"]);
  expect(indexerChange(data)).toMatchObject({ kind: "cardigann", id: "sample", key: undefined });
});

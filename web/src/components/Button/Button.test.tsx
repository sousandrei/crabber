import { expect, it, rs } from "@rstest/core";
import { render } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Button } from "./Button";

it("keeps keyboard focus while blocking duplicate actions until the request finishes", async () => {
  const user = userEvent.setup();
  const action = rs.fn();
  const button = (pending: boolean) => (
    <Button pending={pending} onClick={action}>
      Download
    </Button>
  );
  const view = render(button(false));
  const target = view.getByRole("button", { name: "Download" });

  await user.click(target);
  view.rerender(button(true));
  expect(document.activeElement).toBe(target);
  await user.keyboard("{Enter}");
  await user.click(target);
  expect(action).toHaveBeenCalledTimes(1);

  view.rerender(button(false));
  await user.keyboard("{Enter}");
  expect(action).toHaveBeenCalledTimes(2);
});

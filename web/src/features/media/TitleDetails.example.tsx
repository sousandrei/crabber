import { titles } from "../../../.storybook/artwork/titles";
import { TitleActions } from "./TitleActions.example";
import { TitleDetails } from "./TitleDetails";

export function TitleExample({
  embedded = false,
  title = titles[0].title,
}: {
  embedded?: boolean;
  title?: string;
}) {
  return (
    <TitleDetails
      {...titles[0]}
      title={title}
      heading={embedded ? "h2" : "h1"}
      synopsis="A desert guide retraces her father’s last expedition when a sandstorm uncovers a railway station missing for thirty years."
      actions={<TitleActions title={title} />}
    />
  );
}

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
      title={title}
      heading={embedded ? "h2" : "h1"}
      src={titles[0].src}
      year={titles[0].year}
      runtime="1h 52m"
      rating={8.2}
      synopsis="A desert guide retraces her father’s last expedition when a sandstorm uncovers a railway station missing for thirty years."
      actions={<TitleActions title={title} />}
    />
  );
}

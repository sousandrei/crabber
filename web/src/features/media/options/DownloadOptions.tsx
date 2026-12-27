import { SlidersHorizontal } from "lucide-react";
import { useSyncExternalStore } from "react";
import { Button } from "../../../components/Button/Button";
import { Sheet, SheetClose } from "../../../components/Overlay/Sheet";
import { Popover } from "../../../components/Popover/Popover";
import { DownloadFields, type OptionsProps } from "./DownloadFields";

const phone = window.matchMedia("(max-width: 780px)");
function subscribe(callback: () => void) {
  phone.addEventListener("change", callback);
  return () => phone.removeEventListener("change", callback);
}

export function DownloadOptions({ disabled, ...props }: OptionsProps & { disabled?: boolean }) {
  const mobile = useSyncExternalStore(subscribe, () => phone.matches);
  const { quality, language } = props.value;
  const trigger = (
    <Button
      disabled={disabled}
      variant="ghost"
      aria-label={`Download options, ${quality} · ${language}`}
    >
      <SlidersHorizontal aria-hidden />
      {quality} · {language}
    </Button>
  );
  const fields = <DownloadFields {...props} />;

  if (mobile)
    return (
      <Sheet
        title="Download options"
        trigger={trigger}
        actions={<SheetClose render={<Button>Done</Button>} />}
      >
        {fields}
      </Sheet>
    );
  return (
    <Popover title="Download options" trigger={trigger}>
      {fields}
    </Popover>
  );
}

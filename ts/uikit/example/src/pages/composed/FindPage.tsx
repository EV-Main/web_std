import { useState } from "react";
import { FindField, FindProvider, useBinding, useSection } from "@evinvest/uikit";
import { Block, Caption, PageRoot, Specimen } from "../../gallery/ui";
import { MapPinIcon, UserIcon } from "../../gallery/icons";

function Owners({ said }: { said: (what: string) => void }) {
  useBinding({
    on: { key: "g" },
    label: "Go to",
    children: ["Leads", "Places", "Reviews", "Settings"].map((v) => ({ on: { key: v[0]!.toLowerCase() }, id: `go-${v.toLowerCase()}`, run: { label: v, run: () => said(`Go to ${v}`) } })),
  });
  useBinding({ on: { key: "n" }, id: "next-lead", run: { label: "Next lead", run: () => said("Next lead") } });
  useSection(
    { id: "places", title: "Places", prefix: "place", verb: "Open" },
    ["Aquafix · Guillotière", "Aquafix · Part-Dieu", "Debouchage Lyon 3", "Plombier Villeurbanne", "Chauffage Croix-Rousse"].map((name, i) => ({
      id: String(i),
      title: name,
      subtitle: i === 0 ? "2 reviews suspended · lyon@aquafix.top" : "lyon@aquafix.top",
      keywords: [`${i + 1} rue de la République, Lyon`],
      icon: <MapPinIcon />,
      ...(i === 4 && { disabled: "Removed: restore it from the trash first" }),
      run: () => said(`Open ${name}`),
    })),
  );
  useSection(
    { id: "gmails", title: "Gmails", prefix: "gmail", verb: "Open" },
    Array.from({ length: 9 }, (_, i) => ({ id: String(i), title: `ops${i + 1}.aquafix@gmail.com`, subtitle: `${i % 3} GBPs`, run: () => said(`Open gmail ${i + 1}`) })),
  );
  useSection(
    { id: "people", title: "People", prefix: "@", verb: "Message" },
    ["Ana", "Paul", "Léa"].map((name) => ({ id: name, title: name, subtitle: "Operator", icon: <UserIcon />, run: () => said(`Message ${name}`) })),
  );
  return null;
}

export default function FindPage() {
  const [last, setLast] = useState("nothing yet");
  return (
    <PageRoot title="Find" lede="The page's search: what owners register with useSection, and every key bound now, each keymap scope a section.">
      <FindProvider on={{ key: "/" }}>
        <Owners said={setLast} />
        <Block title="FindField" note="Opens it; Alt+S / too. Try 'aqua', 'place ', '@', 'g ', 'lead'.">
          <Specimen>
            <FindField className="w-72" />
          </Specimen>
          <Caption>Last run: {last}</Caption>
        </Block>
      </FindProvider>
    </PageRoot>
  );
}

import type { PressureRunView } from "@/plan/api/schema-pressure";
import { planSocketAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";
import { fakePlanSocket } from "@/test/fake-plan-socket";

export function socketHarness(store: Store) {
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  return {
    receive: (view: PressureRunView) => fake.receive({ type: "pressure_run", ...view }),
    resync: fake.resync,
    optionsChanged: () => fake.receive({ type: "pressure_options_changed" }),
  };
}

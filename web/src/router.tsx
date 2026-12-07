import { lazy, Suspense } from "react";
import { createBrowserRouter, type RouteObject } from "react-router";

import { StatsLoading } from "@/components/statistics/states";
import { RouteError } from "@/routes/error";
import { Ledger } from "@/routes/ledger";
import { Overview } from "@/routes/overview";
import { Shell } from "@/routes/shell";
import { StagePage } from "@/routes/stage";
import { TerminalPage } from "@/routes/terminal";

/// Loaded on first visit, so the graph and ledger views do not carry the page.
const StatisticsPage = lazy(() =>
  import("@/routes/statistics").then((module) => ({ default: module.StatisticsPage })),
);

/// Route objects, exported so tests can build a memory router from them.
export const routes: RouteObject[] = [
  {
    path: "/",
    element: <Shell />,
    errorElement: <RouteError />,
    children: [
      { index: true, element: <Overview /> },
      { path: "ledger", element: <Ledger /> },
      {
        path: "statistics",
        element: (
          <Suspense
            fallback={
              <div className="st-page st-page-pending">
                <StatsLoading />
              </div>
            }
          >
            <StatisticsPage />
          </Suspense>
        ),
      },
      { path: "stages/:stageId", element: <StagePage /> },
      { path: "terminal/:stageId", element: <TerminalPage /> },
    ],
  },
];

export const router = createBrowserRouter(routes);

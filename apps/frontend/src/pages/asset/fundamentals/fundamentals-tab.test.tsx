import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { periodFixture } from "./fundamentals-fixtures";
import { FundamentalsTab, type FundamentalsView } from "./fundamentals-tab";

const mocks = vi.hoisted(() => ({ getFundamentals: vi.fn(), freePlan: false }));

vi.mock("@/adapters", () => ({ getFundamentals: mocks.getFundamentals }));
vi.mock("@/hooks/use-fructus-account", () => ({ useIsFreePlan: () => mocks.freePlan }));
vi.mock("@/components/pro-upsell", () => ({ ProUpsell: () => <p>upsell</p> }));

const period = (year: number) =>
  periodFixture({
    end: `${year}-12-31`,
    revenue: year * 1_000_000,
    netIncome: 1_000_000,
    epsDiluted: 2,
  });

function show(view: FundamentalsView) {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <FundamentalsTab symbol="ACME" view={view} price={20} />
    </QueryClientProvider>,
  );
}

const load = () => fireEvent.click(screen.getByRole("button", { name: "Load from SEC" }));

beforeEach(() => {
  mocks.freePlan = false;
  mocks.getFundamentals.mockReset().mockResolvedValue({
    configured: true,
    fundamentals: {
      company: "Acme Inc.",
      annual: [period(2025), period(2024), period(2023)],
      quarterly: [],
      trailing: null,
      sharesOutstanding: null,
    },
  });
});

describe("FundamentalsTab", () => {
  it("asks the SEC only after the user does", async () => {
    show("statements");
    expect(mocks.getFundamentals).not.toHaveBeenCalled();
    load();
    expect(await screen.findByText("Acme Inc. · SEC EDGAR")).toBeInTheDocument();
    expect(mocks.getFundamentals).toHaveBeenCalledWith("ACME");
    // One row per year, under the column titles.
    expect(screen.getAllByRole("row")).toHaveLength(4);
  });

  it("shows two years of statements on Free and keeps the indicators for Pro", async () => {
    mocks.freePlan = true;
    show("statements");
    load();
    await screen.findByText("Acme Inc. · SEC EDGAR");
    expect(screen.getAllByRole("row")).toHaveLength(3);

    show("valuation");
    expect(screen.getAllByText("upsell").length).toBeGreaterThan(0);
  });

  it("says when no contact for the SEC is set", async () => {
    mocks.getFundamentals.mockResolvedValue({ configured: false, fundamentals: null });
    show("valuation");
    load();
    expect(await screen.findByText(/no SEC contact set/)).toBeInTheDocument();
  });
});

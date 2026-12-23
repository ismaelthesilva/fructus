import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { periodFixture } from "./fundamentals-fixtures";
import { FundamentalsTab, type FundamentalsView } from "./fundamentals-tab";

const mocks = vi.hoisted(() => ({
  getFundamentals: vi.fn(),
  fetchDividends: vi.fn(),
  freePlan: false,
}));

vi.mock("@/adapters", () => ({
  getFundamentals: mocks.getFundamentals,
  fetchDividends: mocks.fetchDividends,
}));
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

beforeEach(() => {
  mocks.freePlan = false;
  mocks.getFundamentals.mockReset().mockResolvedValue({
    configured: true,
    fundamentals: {
      company: "Acme Inc.",
      currency: "USD",
      annual: [period(2025), period(2024), period(2023)],
      quarterly: [],
      trailing: null,
      sharesOutstanding: null,
    },
  });
});

describe("FundamentalsTab", () => {
  it("shows the statements without being asked", async () => {
    show("statements");
    expect(screen.queryByRole("button", { name: /load/i })).not.toBeInTheDocument();
    expect(await screen.findByText("Acme Inc. · SEC EDGAR")).toBeInTheDocument();
    expect(mocks.getFundamentals).toHaveBeenCalledWith("ACME", undefined);
    // The five pillars sit above the table.
    expect(screen.getByText(/Five pillars:/)).toBeInTheDocument();
    // One row per year, under the column titles.
    expect(screen.getAllByRole("row")).toHaveLength(4);
  });

  it("shows two years of statements on Free and keeps the indicators for Pro", async () => {
    mocks.freePlan = true;
    show("statements");
    await screen.findByText("Acme Inc. · SEC EDGAR");
    expect(screen.getAllByRole("row")).toHaveLength(3);
    expect(screen.queryByText(/Five pillars:/)).not.toBeInTheDocument();

    show("valuation");
    expect(screen.getAllByText("upsell").length).toBeGreaterThan(0);
  });

  it("says when no contact for the SEC is set", async () => {
    mocks.getFundamentals.mockResolvedValue({ configured: false, fundamentals: null });
    show("valuation");
    expect(await screen.findByText(/no SEC contact set/)).toBeInTheDocument();
  });

  it("works out the ceiling prices for a listing without filings", async () => {
    mocks.fetchDividends.mockResolvedValue([{ amount: 1.2, date: Date.now() / 1000 - 1000 }]);
    render(
      <QueryClientProvider client={new QueryClient()}>
        <FundamentalsTab
          symbol={null}
          view="pillars"
          price={16}
          dividend={{ symbol: "ACME3", exchangeMic: "BVMF", currency: "BRL", price: 16 }}
        />
      </QueryClientProvider>,
    );
    expect(mocks.fetchDividends).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Load dividends" }));

    expect(await screen.findByDisplayValue("1.2")).toBeInTheDocument();
    // 7.50% today: the price meets the 6% and 7% ceilings, not 8% or 10%.
    expect(screen.getAllByText("Price is at or below this ceiling")).toHaveLength(2);
    expect(screen.getAllByText("Price is above this ceiling")).toHaveLength(2);
    expect(mocks.getFundamentals).not.toHaveBeenCalled();
  });
});

import type { ParsedAsset } from "./asset-utils";

/** Classes the securities list filters by, in display order. */
export const ASSET_CLASSES = [
  "equity",
  "crypto",
  "bond",
  "option",
  "fx",
  "metal",
  "other",
] as const;

export type AssetClass = (typeof ASSET_CLASSES)[number];
export type AssetClassFilterValue = AssetClass | "all";

export function assetClassOf(asset: Pick<ParsedAsset, "instrumentType">): AssetClass {
  const type = asset.instrumentType?.toLowerCase();
  return ASSET_CLASSES.find((assetClass) => assetClass === type) ?? "other";
}

export function countAssetClasses(assets: ParsedAsset[]): Map<AssetClass, number> {
  const counts = new Map<AssetClass, number>();
  for (const asset of assets) {
    const assetClass = assetClassOf(asset);
    counts.set(assetClass, (counts.get(assetClass) ?? 0) + 1);
  }
  return counts;
}

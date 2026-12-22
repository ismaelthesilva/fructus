import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import { fructusAccount, type FructusAccountRequest } from "@/adapters";

export const FRUCTUS_ACCOUNT_QUERY_KEY = ["fructus-account"];
export const FREE_ACCOUNT_LIMIT = 3;

/**
 * The account as last confirmed. Signed out, or without an accounts service,
 * reading it makes no network request.
 */
export function useFructusAccount() {
  return useQuery({
    queryKey: FRUCTUS_ACCOUNT_QUERY_KEY,
    queryFn: () => fructusAccount({ action: "refresh" }),
    staleTime: 60 * 60 * 1000,
    retry: false,
  });
}

export function useFructusAccountAction() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (request: FructusAccountRequest) => fructusAccount(request),
    onSuccess: (response) =>
      queryClient.setQueryData(FRUCTUS_ACCOUNT_QUERY_KEY, {
        status: response.status,
      }),
  });
}

/** True only when a service is configured and this account is on Free. */
export function useIsFreePlan(): boolean {
  const status = useFructusAccount().data?.status;
  return !!status?.configured && status.plan === "free";
}

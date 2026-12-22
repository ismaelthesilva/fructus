import { ProUpsell } from "@/components/pro-upsell";
import { ChatShell } from "@/features/ai-assistant";
import { useIsFreePlan } from "@/hooks/use-fructus-account";

/**
 * AI Assistant page - main chat interface for Wealthfolio AI.
 */
export default function AiAssistantPage() {
  if (useIsFreePlan()) return <ProUpsell />;
  return <ChatShell className="h-full min-h-0" />;
}

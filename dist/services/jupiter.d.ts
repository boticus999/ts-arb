interface JupiterQuote {
    inAmount: string;
    outAmount: string;
    otherAmountThreshold: string;
    swapMode: string;
    priceImpactPct: string;
    slippageBps: number;
    routePlan: JupiterRoutePlan[];
    contextSlot: number;
}
interface JupiterRoutePlan {
    swapInfo: {
        ammKey: string;
        label: string;
        inputMint: string;
        outputMint: string;
        inAmount: string;
        outAmount: string;
        feeAmount: string;
        feeMint: string;
    };
}
export interface ArbitrageOpportunity {
    tokenA: string;
    tokenB: string;
    inputAmount: string;
    outputAmount: string;
    profit: string;
    profitPercent: string;
    routeDescription: string;
}
export declare function getJupiterQuote(inputMint: string, outputMint: string, amount: string): Promise<JupiterQuote>;
export declare function findArbitrageOpportunities(tokensToMonitor: Array<{
    symbol: string;
    mint: string;
}>, minProfitThreshold?: number): Promise<ArbitrageOpportunity[]>;
export {};

export declare function getRaydiumPools(): Promise<never[]>;
export declare function calculateRaydiumSwap(inputMint: string, outputMint: string, amount: string): Promise<{
    inputAmount: string;
    outputAmount: string;
    fee: string;
}>;

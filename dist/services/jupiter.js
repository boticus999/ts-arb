import fetch from 'node-fetch';
const JUPITER_API_BASE = 'https://quote-api.jup.ag/v6';
// Функция для получения котировки от Jupiter
export async function getJupiterQuote(inputMint, outputMint, amount) {
    try {
        const response = await fetch(`${JUPITER_API_BASE}/quote?inputMint=${inputMint}&outputMint=${outputMint}&amount=${amount}&slippageBps=50`);
        if (!response.ok) {
            const errorText = await response.text();
            throw new Error(`Jupiter API вернул ошибку: ${response.status} ${errorText}`);
        }
        const data = await response.json();
        return data;
    }
    catch (error) {
        console.error('Ошибка при получении котировки от Jupiter:', error);
        throw error;
    }
}
// Вспомогательная функция для создания описания маршрута
function getRouteDescription(routePlan) {
    if (!routePlan || routePlan.length === 0)
        return 'Прямой своп';
    return routePlan.map(step => step.swapInfo.label).join(' → ');
}
// Основная функция для поиска арбитражных возможностей
export async function findArbitrageOpportunities(tokensToMonitor, minProfitThreshold = 0.01) {
    try {
        const opportunities = [];
        const baseAmount = '1000000'; // 1 USDC (6 decimals)
        // Проверяем возможности между всеми парами токенов
        for (let i = 0; i < tokensToMonitor.length; i++) {
            for (let j = 0; j < tokensToMonitor.length; j++) {
                if (i === j)
                    continue;
                const tokenA = tokensToMonitor[i];
                const tokenB = tokensToMonitor[j];
                try {
                    // Получаем котировку через Jupiter для пути A -> B
                    const quoteAB = await getJupiterQuote(tokenA.mint, tokenB.mint, baseAmount);
                    // Получаем котировку для обратного пути B -> A
                    const quoteBA = await getJupiterQuote(tokenB.mint, tokenA.mint, quoteAB.outAmount);
                    // Вычисляем потенциальную прибыль
                    const potentialProfit = parseFloat(quoteBA.outAmount) - parseFloat(baseAmount);
                    const profitInUsdc = potentialProfit / 1000000; // Convert to USDC
                    // Если есть прибыль больше минимального порога
                    if (profitInUsdc > minProfitThreshold) {
                        opportunities.push({
                            tokenA: tokenA.symbol,
                            tokenB: tokenB.symbol,
                            inputAmount: '1 USDC',
                            outputAmount: (parseFloat(quoteBA.outAmount) / 1000000).toFixed(6) + ' USDC',
                            profit: profitInUsdc.toFixed(6) + ' USDC',
                            profitPercent: (profitInUsdc * 100).toFixed(2) + '%',
                            routeDescription: `${tokenA.symbol} → ${tokenB.symbol} (${getRouteDescription(quoteAB.routePlan)}) → ${tokenA.symbol} (${getRouteDescription(quoteBA.routePlan)})`
                        });
                    }
                }
                catch (error) {
                    console.warn(`Ошибка при проверке пары ${tokenA.symbol}-${tokenB.symbol}:`, error);
                    // Продолжаем с другими парами
                    continue;
                }
            }
        }
        return opportunities;
    }
    catch (error) {
        console.error('Ошибка при поиске арбитражных возможностей:', error);
        return [];
    }
}
//# sourceMappingURL=jupiter.js.map
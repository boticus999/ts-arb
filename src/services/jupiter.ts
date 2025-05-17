import fetch from 'node-fetch';

const JUPITER_API_BASE = 'https://quote-api.jup.ag/v6';

// Типы данных для Jupiter API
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

// Интерфейс для торговой возможности
export interface ArbitrageOpportunity {
  tokenA: string;
  tokenB: string;
  inputAmount: string;
  outputAmount: string;
  profit: string;
  profitPercent: string;
  routeDescription: string;
}

// Функция для получения котировки от Jupiter
export async function getJupiterQuote(
  inputMint: string, 
  outputMint: string, 
  amount: string
): Promise<JupiterQuote> {
  try {
    const response = await fetch(
      `${JUPITER_API_BASE}/quote?inputMint=${inputMint}&outputMint=${outputMint}&amount=${amount}&slippageBps=50`
    );
    
    if (!response.ok) {
      const errorText = await response.text();
      throw new Error(`Jupiter API вернул ошибку: ${response.status} ${errorText}`);
    }
    
    const data = await response.json() as JupiterQuote;
    return data;
  } catch (error) {
    console.error('Ошибка при получении котировки от Jupiter:', error);
    throw error;
  }
}

// Вспомогательная функция для создания описания маршрута
function getRouteDescription(routePlan: JupiterRoutePlan[] | undefined): string {
  if (!routePlan || routePlan.length === 0) return 'Прямой своп';
  return routePlan.map(step => step.swapInfo.label).join(' → ');
}

// Основная функция для поиска арбитражных возможностей
export async function findArbitrageOpportunities(
  tokensToMonitor: Array<{ symbol: string; mint: string }>,
  minProfitThreshold: number = 0.01
): Promise<ArbitrageOpportunity[]> {
  try {
    const opportunities: ArbitrageOpportunity[] = [];
    const baseAmount = '1000000'; // 1 USDC (6 decimals)
    
    // Проверяем возможности между всеми парами токенов
    for (let i = 0; i < tokensToMonitor.length; i++) {
      for (let j = 0; j < tokensToMonitor.length; j++) {
        if (i === j) continue;
        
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
        } catch (error) {
          console.warn(`Ошибка при проверке пары ${tokenA.symbol}-${tokenB.symbol}:`, error);
          // Продолжаем с другими парами
          continue;
        }
      }
    }
    
    return opportunities;
  } catch (error) {
    console.error('Ошибка при поиске арбитражных возможностей:', error);
    return [];
  }
}
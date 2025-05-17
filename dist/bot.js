import { Connection, Keypair } from '@solana/web3.js';
import * as bs58 from 'bs58';
import { findArbitrageOpportunities } from './services/jupiter.js';
import { sendTelegramNotification } from './services/telegram.js';
// Инициализация подключения к Solana
const connection = new Connection(process.env.RPC_ENDPOINT || 'https://api.mainnet-beta.solana.com');
// Инициализация кошелька из приватного ключа
const initializeWallet = () => {
    const privateKeyString = process.env.WALLET_PRIVATE_KEY;
    if (!privateKeyString) {
        console.warn('Приватный ключ не указан. Бот будет работать только в режиме мониторинга.');
        return null;
    }
    try {
        console.log(`Попытка инициализации кошелька. Приватный ключ ${privateKeyString.substring(0, 3)}...${privateKeyString.substring(privateKeyString.length - 3)}`);
        // Проверяем, не является ли ключ массивом чисел
        if (privateKeyString.startsWith('[') && privateKeyString.endsWith(']')) {
            try {
                // Если ключ в формате [1,2,3,4...]
                const privateKeyArray = JSON.parse(privateKeyString);
                const uint8Array = new Uint8Array(privateKeyArray);
                const wallet = Keypair.fromSecretKey(uint8Array);
                console.log(`✅ Кошелек успешно инициализирован. Публичный ключ: ${wallet.publicKey.toString()}`);
                return wallet;
            }
            catch (jsonError) {
                console.error('Ошибка при разборе массива приватного ключа:', jsonError);
            }
        }
        // Стандартный подход - ключ в формате base58
        const wallet = Keypair.fromSecretKey(bs58.decode(privateKeyString));
        console.log(`✅ Кошелек успешно инициализирован. Публичный ключ: ${wallet.publicKey.toString()}`);
        return wallet;
    }
    catch (error) {
        console.error('Ошибка при инициализации кошелька:', error);
        console.error('Проверьте правильность формата приватного ключа. Он должен быть в формате base58 или массивом чисел [1,2,3...]');
        return null;
    }
};
const wallet = initializeWallet();
// Токены для мониторинга
const TOKENS_TO_MONITOR = [
    { symbol: 'SOL', mint: 'So11111111111111111111111111111111111111112' },
    { symbol: 'USDC', mint: 'EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v' },
    { symbol: 'BONK', mint: 'DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263' },
    { symbol: 'ORCA', mint: 'orcaEKTdK7LKz57vaAYr9QeNsVEPfiu6QeMU1kektZE' },
    { symbol: 'RAY', mint: '4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R' },
    // Добавьте другие токены по вашему выбору
];
// Основная функция для запуска мониторинга
export async function startMonitoring(intervalMs = 60000) {
    console.log('Запуск мониторинга арбитражных возможностей...');
    // Функция проверки возможностей
    const checkOpportunities = async () => {
        try {
            console.log(`[${new Date().toISOString()}] Поиск арбитражных возможностей...`);
            const opportunities = await findArbitrageOpportunities(TOKENS_TO_MONITOR, parseFloat(process.env.MIN_PROFIT_THRESHOLD || '0.01'));
            if (opportunities.length > 0) {
                console.log(`Найдено ${opportunities.length} возможностей!`);
                // Подробно выводим в консоль найденные возможности
                opportunities.forEach((opp, index) => {
                    console.log(`\n🟢 Возможность #${index + 1}:`);
                    console.log(`  Путь обмена: ${opp.tokenA} → ${opp.tokenB} → ${opp.tokenA}`);
                    console.log(`  Вход: ${opp.inputAmount}`);
                    console.log(`  Выход: ${opp.outputAmount}`);
                    console.log(`  Прибыль: ${opp.profit} (${opp.profitPercent})`);
                    console.log(`  Маршрут: ${opp.routeDescription}`);
                });
                // Отправляем уведомления о найденных возможностях в Telegram
                for (const opp of opportunities) {
                    const message = `🔍 Найдена возможность арбитража!\n\n` +
                        `${opp.tokenA} → ${opp.tokenB} → ${opp.tokenA}\n` +
                        `Вход: ${opp.inputAmount}\n` +
                        `Выход: ${opp.outputAmount}\n` +
                        `Прибыль: ${opp.profit} (${opp.profitPercent})\n\n` +
                        `Маршрут: ${opp.routeDescription}`;
                    try {
                        await sendTelegramNotification(message);
                    }
                    catch (err) {
                        console.log('Уведомление в Telegram не отправлено, но бот продолжает работать.');
                    }
                }
            }
            else {
                console.log('Выгодных возможностей не найдено');
            }
        }
        catch (error) {
            console.error('Ошибка при проверке арбитражных возможностей:', error);
        }
    };
    // Немедленный запуск первой проверки
    await checkOpportunities();
    // Настройка регулярных проверок
    setInterval(checkOpportunities, intervalMs);
}
//# sourceMappingURL=bot.js.map
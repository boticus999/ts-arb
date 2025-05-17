import { config } from 'dotenv';
import { startMonitoring } from './bot.js';
import fs from 'fs';
import path from 'path';
// Загружаем переменные окружения из .env файла с выводом информации
console.log('Загрузка переменных окружения...');
// Пытаемся найти .env файл
const envPath = path.resolve(process.cwd(), '.env');
if (fs.existsSync(envPath)) {
    console.log(`Файл .env найден: ${envPath}`);
    const result = config();
    if (result.error) {
        console.error('Ошибка при загрузке .env файла:', result.error);
    }
    else {
        console.log('Файл .env успешно загружен');
    }
}
else {
    console.warn(`Файл .env не найден по пути: ${envPath}`);
    console.warn('Ищем переменные окружения в системе...');
}
// Проверяем наличие обязательных переменных
const requiredEnvVars = ['RPC_ENDPOINT'];
const missingVars = requiredEnvVars.filter(envVar => !process.env[envVar]);
if (missingVars.length > 0) {
    console.error(`Ошибка: Отсутствуют обязательные переменные окружения: ${missingVars.join(', ')}`);
    process.exit(1);
}
// Проверяем и выводим информацию о конфигурации бота
console.log('Конфигурация бота:');
console.log(`- RPC-эндпоинт: ${process.env.RPC_ENDPOINT}`);
console.log(`- Приватный ключ: ${process.env.WALLET_PRIVATE_KEY ? 'Установлен' : 'Не установлен'}`);
console.log(`- Telegram бот: ${process.env.TELEGRAM_BOT_TOKEN ? 'Настроен' : 'Не настроен'}`);
console.log(`- Telegram чат ID: ${process.env.TELEGRAM_CHAT_ID || 'Не установлен'}`);
console.log(`- Порог минимальной прибыли: ${process.env.MIN_PROFIT_THRESHOLD || '0.01'} USDC`);
// Запуск бота
const monitoringInterval = parseInt(process.env.MONITORING_INTERVAL || '60000', 10);
console.log(`Запуск бота с интервалом мониторинга: ${monitoringInterval}ms`);
startMonitoring(monitoringInterval).catch(error => {
    console.error('Критическая ошибка при запуске бота:', error);
    process.exit(1);
});
//# sourceMappingURL=index.js.map
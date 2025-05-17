import fetch from 'node-fetch';
// Функция для отправки уведомлений в Telegram
export async function sendTelegramNotification(message) {
    const botToken = process.env.TELEGRAM_BOT_TOKEN;
    const chatId = process.env.TELEGRAM_CHAT_ID;
    if (!botToken || !chatId) {
        console.log('Конфигурация Telegram не настроена, пропускаем отправку уведомления');
        console.log('Сообщение:', message);
        return;
    }
    try {
        const response = await fetch(`https://api.telegram.org/bot${botToken}/sendMessage`, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
                chat_id: chatId,
                text: message,
                parse_mode: 'HTML'
            })
        });
        if (!response.ok) {
            const errorText = await response.text();
            throw new Error(`Telegram API вернул ошибку: ${response.status} ${errorText}`);
        }
        console.log('Уведомление успешно отправлено в Telegram');
    }
    catch (error) {
        console.error('Ошибка при отправке уведомления в Telegram:', error);
    }
}
//# sourceMappingURL=telegram.js.map
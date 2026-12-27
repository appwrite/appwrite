const fs = require('fs');

module.exports = async(context) => {
    if (context.req.query.long) {
        // 3 bytes per character, so the limit falls inside one.
        for (let i = 0; i < 42; i++) {
            context.log('€'.repeat(8000));
            context.error('€'.repeat(8000));
        }
        return context.res.text('long');
    }

    // The logger only takes text. A runtime's logs can still hold any bytes.
    // The runtime opens its two log files in the background, so wait for both.
    let files = [];
    while ((files = fs.readdirSync('/mnt/logs')).length < 2) {
        await new Promise((resolve) => setTimeout(resolve, 5));
    }
    for (const file of files) {
        fs.appendFileSync(`/mnt/logs/${file}`, Buffer.from([0x61, 0xff, 0x62, 0xe2, 0x82, 0x63]));
    }
    return context.res.text('invalid');
};

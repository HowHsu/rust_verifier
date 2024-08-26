// block_listener.js

const { ethers } = require('ethers');

const rpcUrl = 'http://34.124.144.235:9944';
const provider = new ethers.JsonRpcProvider(rpcUrl);

async function main() {
    provider.on('block', async (blockNumber) => {
        console.log(blockNumber);
    });
}

main().catch(console.error);


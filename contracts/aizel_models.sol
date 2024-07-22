// SPDX-License-Identifier: MIT
pragma solidity ^0.8.0;

import "./MultiOwnerNFT.sol";
import "./escrow-simple.sol";

contract Models is MultiOwnerNFT, Escrow {
    struct Model {
        uint256 modelId;
        bytes32 merkleRoot;
        bytes32[] chunks;
        uint64 size;
        uint256 inferCounts;
    }

    mapping(string => Model) public models;
    uint256 app_id;

    event ModelUploaded(string model_name, uint256 model_id, uint64 size);
    event ModelTransferred();
    constructor() MultiOwnerNFT() Escrow() {
        app_id = newApp("aizel_models", "https://aizel", 1000); 
    }

    // care about size
    function upload(uint256 init_value, string memory model_name, bytes32 merkle_root, bytes32[] memory chunks, uint64 size) external returns (uint256) {
        uint256 model_id = mintToken(model_name, init_value);
        models[model_name] = Model(model_id, merkle_root, chunks, size, 0);
        emit ModelUploaded(model_name, model_id, size);

        return model_id;
    }

    function buy(uint256 model_id, address seller, uint256 amount, uint256 coinAddr) external payable {
        require(isOwner(model_id, seller), "seller is not an owner of this model");

        payOrder(app_id, amount, coinAddr, seller, 0);

    }

    function confirm(uint256 orderId) external {
        confirmDone(orderId);
        // transfer nft

        emit ModelTransferred();
    }
}

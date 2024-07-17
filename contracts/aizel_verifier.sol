// SPDX-License-Identifier: UNLICENSED

pragma solidity ^0.8.20;
import "@openzeppelin/contracts/access/Ownable.sol";
import "@openzeppelin/contracts/utils/math/SafeMath.sol";

contract Verifier {
    using SafeMath for uint256;

	uint256 public constant STAKE_AMOUNT = 100;

    // Mapping verifier => stake amount
    mapping(address => uint256) public verifiers;
    uint256 public totalStakes;

    // Mapping requestId => closed or not
    mapping(uint256 => bool) public requestVerified;
    // Mapping requestId => verifiers voting Yes
    mapping(uint256 => address[]) public votesY;
    // Mapping requestId => verifiers voting No
    mapping(uint256 => address[]) public votesN;
    // Mapping requestId => amount for No, Yes, and both
    mapping(uint256 => uint256[3]) public votesValue;
    // Mapping requestId => (verifier => has voted or not)
    mapping(address => mapping(uint256 => bool)) public hasVoted;
    // Mapping verifier => the number of votes in process, this is for withdrawal
    mapping(address => uint256) public voteInProcess;

    constructor() {}

    function stakeVerifiers() external payable {
        if (verifiers[msg.sender] == 0) {
            require(msg.value >= STAKE_AMOUNT, "Not enough stake value");
        }

        verifiers[msg.sender] += msg.value;
        totalStakes += msg.value;
    }

    function withdrawVerifiers() external {
        address sender = msg.sender;
        uint256 amount = verifiers[sender];

        require(voteInProcess[sender] == 0, "your vote is in process");

        if (amount == 0) {
            return;
        }

        totalStakes -= amount;
        delete verifiers[sender];
        payable(sender).transfer(amount);

    }

    function vote(uint256 reqId, bool res) external {
        address sender = msg.sender;

        require(verifiers[msg.sender] >= STAKE_AMOUNT, "only full staked verifiers can vote");
        require(!requestVerified[reqId], "the inference verification has been closed");
        require(!hasVoted[msg.sender][reqId], "cannot double vote");

        if (res) {
            votesY[reqId].push(sender);
            votesValue[reqId][1] += verifiers[sender];
        } else {
            votesN[reqId].push(sender);
            votesValue[reqId][0] += verifiers[sender];
        }

        votesValue[reqId][2] += verifiers[sender];
        hasVoted[sender][reqId] = true;
        voteInProcess[sender]++;

		// TODO: the verifier which calls vote() and jump into this spends more gas
		// than other ones.
        if (votesValue[reqId][2].mul(3) > totalStakes.mul(2)) {
            requestVerified[reqId] = true;
            issueSlashAndReward(reqId);
        }
    }

    function issueSlashAndReward(uint256 reqId) private {
        bool inferApproved = votesValue[reqId][1] >= votesValue[reqId][0];
        address[] storage rewardList = inferApproved ? votesY[reqId] : votesN[reqId];
        address[] storage slashList = inferApproved ? votesN[reqId] : votesY[reqId];

        for (uint256 i = 0; i < rewardList.length; i++) {
            address ver = rewardList[i];
            uint256 rewards = verifiers[ver].div(50);

            totalStakes += rewards;
            verifiers[ver] += rewards;
            voteInProcess[ver]--;
        }

        for (uint256 i = 0; i < slashList.length; i++) {
            address ver = slashList[i];
            uint256 slashment = verifiers[ver].div(50);

            totalStakes -= slashment;
            verifiers[ver] -= slashment;
            voteInProcess[ver]--;
        }
    }
}


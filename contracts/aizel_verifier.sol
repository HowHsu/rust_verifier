// SPDX-License-Identifier: UNLICENSED

pragma solidity ^0.8.20;
import "@openzeppelin/contracts/access/Ownable.sol";
import "@openzeppelin/contracts/utils/math/SafeMath.sol";

contract Inference is Ownable {
    using SafeMath for uint256;

    struct Request {
        address requester;
        string node;
        string model;
        string input;
        string pubkey;
    }

    struct RequestRecord {
        bytes32 request;
        bytes32 output;
    }

    // Mapping requestId => RequestRecord
    mapping(uint256 => RequestRecord) public requestRecords;
    uint256 public nextRequestId;

    // Mapping verifier => stake amount
    mapping(address => uint256) public verifiers;
    uint256 public totalStakes;

    // Mapping requestId => closed or not
    mapping(uint256 => bool) public inferenceVerified;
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

    event InferenceRequested(
        uint256 indexed requestId,
        address indexed requester,
        string node,
        string model,
        string input,
        string pubkey,
        bytes32 requestHash
    );

    event InferenceCompleted(uint256 indexed requestId, string output);

    constructor() Ownable(msg.sender) {}

    function stakeVerifiers() external payable {
        if (verifiers[msg.sender] == 0) {
            require(msg.value >= 32 ether, "Stake value smaller than 32 ether");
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

    function vote(uint256 inferId, bool res) external {
        address sender = msg.sender;

        require(verifiers[msg.sender] >= 32 ether, "only full staked verifiers can vote");
        require(!inferenceVerified[inferId], "the inference verification has been closed");
        require(!hasVoted[msg.sender][inferId], "cannot double vote");

        if (res) {
            votesY[inferId].push(sender);
            votesValue[inferId][1] += verifiers[sender];
        } else {
            votesN[inferId].push(sender);
            votesValue[inferId][0] += verifiers[sender];
        }

        votesValue[inferId][2] += verifiers[sender];
        hasVoted[sender][inferId] = true;
        voteInProcess[sender]++;

		// TODO: the verifier which calls vote() and jump into this spends more gas
		// than other ones.
        if (votesValue[inferId][2].mul(3) > totalStakes.mul(2)) {
            inferenceVerified[inferId] = true;
            issueSlashAndReward(inferId);
        }
    }

    function issueSlashAndReward(uint256 inferId) private {
        bool inferApproved = votesValue[inferId][1] >= votesValue[inferId][0];
        address[] storage rewardList = inferApproved ? votesY[inferId] : votesN[inferId];
        address[] storage slashList = inferApproved ? votesN[inferId] : votesY[inferId];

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

    function requestInference(
        address requester,
        string calldata node,
        string calldata model,
        string calldata input,
        string calldata pubkey
    ) external onlyOwner returns (uint256 requestId) {
        require(bytes(model).length > 0, "Model cannot be empty");
        require(bytes(input).length > 0, "Input cannot be empty");

        requestId = nextRequestId;
        nextRequestId++;

        bytes32 requestHash = hash(
            Request(requester, node, model, input, pubkey)
        );
        requestRecords[requestId] = RequestRecord(requestHash, "");

        emit InferenceRequested(
            requestId,
            requester,
            node,
            model,
            input,
            pubkey,
            requestHash
        );
    }

    function submitInference(
        uint256 requestId,
        string memory output
    ) external onlyOwner {
        require(requestId < nextRequestId, "Invalid requestId");
        require(bytes(output).length > 0, "Output cannot be empty");

        RequestRecord storage requestRecord = requestRecords[requestId];
        require(
            requestRecord.output == "",
            "This inference has already been completed"
        );

        requestRecord.output = keccak256(abi.encodePacked(output));

        emit InferenceCompleted(requestId, output);
    }

    function hash(Request memory _request) public pure returns (bytes32) {
        return
            keccak256(
                abi.encodePacked(
                    _request.requester,
                    _request.node,
                    _request.model,
                    _request.input,
                    _request.pubkey
                )
            );
    }
}


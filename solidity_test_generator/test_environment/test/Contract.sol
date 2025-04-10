const { expect } = require("chai");
describe("MyTest", function () {
it("should run", async function () {
const contract = await ethers.deployContract("Contract");
await expect(contract.func_b_c(1, 1))
.to.emit(contract, "Verdict")
.withArgs(2);
await expect(contract.func_c(1))
.to.emit(contract, "Verdict")
.withArgs(2);
await expect(contract.func_b(1))
.to.emit(contract, "Verdict")
.withArgs(2);
await expect(contract.func_a_c(1, 1))
.to.emit(contract, "Verdict")
.withArgs(3);
await expect(contract.func_a(1))
.to.emit(contract, "Verdict")
.withArgs(3);
await expect(contract.func_a_b(1, 1))
.to.emit(contract, "Verdict")
.withArgs(3);
await expect(contract.func_a_b_c(1, 1, 1))
.to.emit(contract, "Verdict")
.withArgs(3);
});
});
